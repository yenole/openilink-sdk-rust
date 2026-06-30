use crate::Client;
use crate::error::{IlinkError, Result};
use crate::types::GetUpdatesResp;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;

const MAX_CONSECUTIVE_FAILURES: usize = 3;
const BACKOFF_DELAY: Duration = Duration::from_secs(30);
const RETRY_DELAY: Duration = Duration::from_secs(2);

#[derive(Default, Clone)]
pub struct MonitorOptions {
    pub initial_buf: String,
    pub on_buf_update: Option<Arc<dyn Fn(&str) + Send + Sync>>,
    pub on_error: Option<Arc<dyn Fn(&IlinkError) + Send + Sync>>,
    pub on_session_expired: Option<Arc<dyn Fn() + Send + Sync>>,
    pub on_response: Option<Arc<dyn Fn(&GetUpdatesResp) + Send + Sync>>,
}

impl Client {
    pub async fn monitor<F, Fut>(
        &self,
        cancel: CancellationToken,
        handler: F,
        options: MonitorOptions,
    ) -> Result<()>
    where
        F: Fn(crate::types::WeixinMessage) -> Fut + Send + Sync,
        Fut: Future<Output = ()> + Send,
    {
        let mut buf = options.initial_buf;
        let mut failures = 0_usize;
        let mut next_timeout_ms = None;

        loop {
            if cancel.is_cancelled() {
                return Err(IlinkError::Cancelled);
            }

            let resp = tokio::select! {
                _ = cancel.cancelled() => return Err(IlinkError::Cancelled),
                result = self.get_updates(&buf, next_timeout_ms) => result,
            };

            let resp = match resp {
                Ok(resp) => resp,
                Err(err) => {
                    failures += 1;
                    if let Some(cb) = &options.on_error {
                        cb(&err);
                    }
                    let delay = if failures >= MAX_CONSECUTIVE_FAILURES {
                        failures = 0;
                        BACKOFF_DELAY
                    } else {
                        RETRY_DELAY
                    };
                    sleep_cancelable(&cancel, delay).await?;
                    continue;
                }
            };

            if resp.longpolling_timeout_ms > 0 {
                next_timeout_ms = Some(resp.longpolling_timeout_ms);
            }

            if resp.ret != 0 || resp.errcode != 0 {
                let err = IlinkError::api(resp.ret, resp.errcode, resp.errmsg.clone());
                if err.is_session_expired() {
                    if let Some(cb) = &options.on_session_expired {
                        cb();
                    }
                    if let Some(cb) = &options.on_error {
                        cb(&err);
                    }
                    failures = 0;
                    sleep_cancelable(&cancel, Duration::from_secs(60 * 60)).await?;
                    continue;
                }

                failures += 1;
                if let Some(cb) = &options.on_error {
                    cb(&err);
                }
                let delay = if failures >= MAX_CONSECUTIVE_FAILURES {
                    failures = 0;
                    BACKOFF_DELAY
                } else {
                    RETRY_DELAY
                };
                sleep_cancelable(&cancel, delay).await?;
                continue;
            }

            failures = 0;

            if let Some(cb) = &options.on_response {
                cb(&resp);
            }

            if !resp.get_updates_buf.is_empty() {
                buf = resp.get_updates_buf.clone();
                if let Some(cb) = &options.on_buf_update {
                    cb(&buf);
                }
            }

            for msg in resp.msgs {
                if !msg.context_token.is_empty() && !msg.from_user_id.is_empty() {
                    self.set_context_token(msg.from_user_id.clone(), msg.context_token.clone());
                }
                handler(msg).await;
            }
        }
    }
}

async fn sleep_cancelable(cancel: &CancellationToken, delay: Duration) -> Result<()> {
    tokio::select! {
        _ = cancel.cancelled() => Err(IlinkError::Cancelled),
        _ = sleep(delay) => Ok(()),
    }
}
