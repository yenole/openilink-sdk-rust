use crate::client::DEFAULT_LONG_POLL_TIMEOUT;
use crate::error::{IlinkError, Result};
use crate::types::{LoginResult, QrCodeResponse, QrStatusResponse};
use crate::{Client, helpers::ensure_trailing_slash};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{sleep, timeout};
use url::Url;

const MAX_QR_REFRESH_COUNT: usize = 3;
const DEFAULT_LOGIN_TIMEOUT: Duration = Duration::from_secs(8 * 60);

#[derive(Default, Clone)]
pub struct LoginCallbacks {
    pub on_qrcode: Option<Arc<dyn Fn(&str) + Send + Sync>>,
    pub on_scanned: Option<Arc<dyn Fn() + Send + Sync>>,
    pub on_expired: Option<Arc<dyn Fn(usize, usize) + Send + Sync>>,
}

impl Client {
    pub async fn fetch_qrcode(&self) -> Result<QrCodeResponse> {
        let base = ensure_trailing_slash(&self.base_url().await);
        let mut url = Url::parse(&base)?.join("ilink/bot/get_bot_qrcode")?;
        url.query_pairs_mut()
            .append_pair("bot_type", &self.bot_type());
        let api_resp = self
            .get_raw_url(url.as_str(), DEFAULT_LONG_POLL_TIMEOUT)
            .await?;
        let mut resp: QrCodeResponse = serde_json::from_slice(&api_resp.body)?;
        resp.raw_response = Some(api_resp);
        Ok(resp)
    }

    pub async fn poll_qr_status(
        &self,
        qrcode: &str,
        base_url: Option<&str>,
    ) -> Result<QrStatusResponse> {
        let base_url = match base_url {
            Some(base_url) if !base_url.is_empty() => base_url.to_owned(),
            _ => self.base_url().await,
        };
        let base = ensure_trailing_slash(&base_url);
        let mut url = Url::parse(&base)?.join("ilink/bot/get_qrcode_status")?;
        url.query_pairs_mut().append_pair("qrcode", qrcode);
        match self
            .get_raw_url(url.as_str(), DEFAULT_LONG_POLL_TIMEOUT)
            .await
        {
            Ok(api_resp) => {
                let mut resp: QrStatusResponse = serde_json::from_slice(&api_resp.body)?;
                resp.raw_response = Some(api_resp);
                Ok(resp)
            }
            Err(IlinkError::Reqwest(err))
                if err.is_timeout() || err.is_connect() || err.is_request() =>
            {
                Ok(QrStatusResponse {
                    status: "wait".into(),
                    ..Default::default()
                })
            }
            Err(IlinkError::Http { .. }) => Ok(QrStatusResponse {
                status: "wait".into(),
                ..Default::default()
            }),
            Err(err) => Err(err),
        }
    }

    pub async fn login_with_qr(&self, callbacks: Option<LoginCallbacks>) -> Result<LoginResult> {
        let callbacks = callbacks.unwrap_or_default();
        match timeout(DEFAULT_LOGIN_TIMEOUT, self.login_with_qr_inner(callbacks)).await {
            Ok(result) => result,
            Err(_) => Ok(LoginResult {
                message: "login timeout".into(),
                ..Default::default()
            }),
        }
    }

    async fn login_with_qr_inner(&self, callbacks: LoginCallbacks) -> Result<LoginResult> {
        let qr_base_url = self.login_base_url();
        let saved_base_url = self.base_url().await;
        self.set_base_url(qr_base_url.clone()).await;
        let qr = self.fetch_qrcode().await;
        self.set_base_url(saved_base_url).await;
        let qr = qr?;

        if let Some(cb) = &callbacks.on_qrcode {
            cb(&qr.qrcode_img_content);
        }

        let mut scanned_notified = false;
        let mut refresh_count = 1;
        let mut current_qr = qr.qrcode;
        let mut poll_base_url = qr_base_url.clone();

        loop {
            let status = self
                .poll_qr_status(&current_qr, Some(&poll_base_url))
                .await?;
            match status.status.as_str() {
                "wait" => {}
                "scaned" => {
                    if !scanned_notified {
                        scanned_notified = true;
                        if let Some(cb) = &callbacks.on_scanned {
                            cb();
                        }
                    }
                }
                "scaned_but_redirect" => {
                    if !status.redirect_host.is_empty() {
                        poll_base_url = format!("https://{}", status.redirect_host);
                    }
                }
                "expired" => {
                    refresh_count += 1;
                    if refresh_count > MAX_QR_REFRESH_COUNT {
                        return Ok(LoginResult {
                            message: "QR code expired too many times".into(),
                            ..Default::default()
                        });
                    }
                    if let Some(cb) = &callbacks.on_expired {
                        cb(refresh_count, MAX_QR_REFRESH_COUNT);
                    }
                    let saved_base_url = self.base_url().await;
                    self.set_base_url(qr_base_url.clone()).await;
                    let new_qr = self.fetch_qrcode().await;
                    self.set_base_url(saved_base_url).await;
                    let new_qr = new_qr?;
                    current_qr = new_qr.qrcode;
                    scanned_notified = false;
                    if let Some(cb) = &callbacks.on_qrcode {
                        cb(&new_qr.qrcode_img_content);
                    }
                }
                "confirmed" => {
                    if status.ilink_bot_id.is_empty() {
                        return Ok(LoginResult {
                            message: "server did not return bot ID".into(),
                            ..Default::default()
                        });
                    }
                    self.set_token(status.bot_token.clone()).await;
                    if !status.baseurl.is_empty() {
                        self.set_base_url(status.baseurl.clone()).await;
                    }
                    return Ok(LoginResult {
                        connected: true,
                        bot_token: status.bot_token,
                        bot_id: status.ilink_bot_id,
                        base_url: status.baseurl,
                        user_id: status.ilink_user_id,
                        message: "connected".into(),
                    });
                }
                _ => {}
            }
            sleep(Duration::from_secs(1)).await;
        }
    }
}
