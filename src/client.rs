use crate::error::{IlinkError, Result};
use crate::helpers::{
    encode_client_version, ensure_trailing_slash, generate_client_id, random_wechat_uin,
};
use crate::types::*;
use dashmap::DashMap;
use reqwest::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, HeaderMap, HeaderValue};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use url::Url;

pub(crate) const DEFAULT_LONG_POLL_TIMEOUT: Duration = Duration::from_secs(35);
pub(crate) const DEFAULT_API_TIMEOUT: Duration = Duration::from_secs(15);
pub(crate) const DEFAULT_CONFIG_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Client {
    pub(crate) inner: Arc<ClientInner>,
}

pub(crate) struct ClientInner {
    pub base_url: RwLock<String>,
    pub cdn_base_url: String,
    pub login_base_url: String,
    pub token: RwLock<String>,
    pub bot_type: String,
    pub version: String,
    pub route_tag: Option<String>,
    pub http: reqwest::Client,
    pub context_tokens: DashMap<String, String>,
    pub silk_decoder: RwLock<Option<Arc<dyn crate::voice::SilkDecoder>>>,
}

#[derive(Clone)]
pub struct ClientBuilder {
    base_url: String,
    cdn_base_url: String,
    login_base_url: String,
    token: String,
    bot_type: String,
    version: String,
    route_tag: Option<String>,
    http: Option<reqwest::Client>,
    silk_decoder: Option<Arc<dyn crate::voice::SilkDecoder>>,
}

impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.into(),
            cdn_base_url: DEFAULT_CDN_BASE_URL.into(),
            login_base_url: DEFAULT_BASE_URL.into(),
            token: String::new(),
            bot_type: DEFAULT_BOT_TYPE.into(),
            version: ILINK_CHANNEL_VERSION.into(),
            route_tag: None,
            http: None,
            silk_decoder: None,
        }
    }
}

impl ClientBuilder {
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.token = token.into();
        self
    }

    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        let base_url = base_url.into();
        self.login_base_url = base_url.clone();
        self.base_url = base_url;
        self
    }

    pub fn cdn_base_url(mut self, cdn_base_url: impl Into<String>) -> Self {
        self.cdn_base_url = cdn_base_url.into();
        self
    }

    pub fn bot_type(mut self, bot_type: impl Into<String>) -> Self {
        self.bot_type = bot_type.into();
        self
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    pub fn route_tag(mut self, route_tag: impl Into<String>) -> Self {
        self.route_tag = Some(route_tag.into());
        self
    }

    pub fn http_client(mut self, http: reqwest::Client) -> Self {
        self.http = Some(http);
        self
    }

    pub fn silk_decoder(mut self, decoder: impl crate::voice::SilkDecoder + 'static) -> Self {
        self.silk_decoder = Some(Arc::new(decoder));
        self
    }

    pub fn build(self) -> Client {
        Client {
            inner: Arc::new(ClientInner {
                base_url: RwLock::new(self.base_url),
                cdn_base_url: self.cdn_base_url,
                login_base_url: self.login_base_url,
                token: RwLock::new(self.token),
                bot_type: self.bot_type,
                version: self.version,
                route_tag: self.route_tag,
                http: self.http.unwrap_or_default(),
                context_tokens: DashMap::new(),
                silk_decoder: RwLock::new(self.silk_decoder),
            }),
        }
    }
}

impl Client {
    pub fn new(token: impl Into<String>) -> Self {
        Self::builder().token(token).build()
    }

    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    pub async fn token(&self) -> String {
        self.inner.token.read().await.clone()
    }

    pub async fn set_token(&self, token: impl Into<String>) {
        *self.inner.token.write().await = token.into();
    }

    pub async fn base_url(&self) -> String {
        self.inner.base_url.read().await.clone()
    }

    pub async fn set_base_url(&self, base_url: impl Into<String>) {
        *self.inner.base_url.write().await = base_url.into();
    }

    pub fn cdn_base_url(&self) -> String {
        self.inner.cdn_base_url.clone()
    }

    pub(crate) fn login_base_url(&self) -> String {
        self.inner.login_base_url.clone()
    }

    pub(crate) fn bot_type(&self) -> String {
        if self.inner.bot_type.is_empty() {
            DEFAULT_BOT_TYPE.into()
        } else {
            self.inner.bot_type.clone()
        }
    }

    pub(crate) fn http_client(&self) -> reqwest::Client {
        self.inner.http.clone()
    }

    pub(crate) fn build_base_info(&self) -> BaseInfo {
        BaseInfo {
            channel_version: self.inner.version.clone(),
        }
    }

    fn header_value(value: String) -> HeaderValue {
        HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static(""))
    }

    pub(crate) fn common_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("iLink-App-Id", HeaderValue::from_static(ILINK_APP_ID));
        headers.insert(
            "iLink-App-ClientVersion",
            Self::header_value(encode_client_version(&self.inner.version).to_string()),
        );
        if let Some(route_tag) = &self.inner.route_tag {
            if !route_tag.is_empty() {
                headers.insert("SKRouteTag", Self::header_value(route_tag.clone()));
            }
        }
        headers
    }

    pub(crate) async fn build_headers(&self, body_len: usize) -> HeaderMap {
        let mut headers = self.common_headers();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(
            "AuthorizationType",
            HeaderValue::from_static("ilink_bot_token"),
        );
        headers.insert(CONTENT_LENGTH, Self::header_value(body_len.to_string()));
        headers.insert("X-WECHAT-UIN", Self::header_value(random_wechat_uin()));
        let token = self.inner.token.read().await.trim().to_owned();
        if !token.is_empty() {
            headers.insert(AUTHORIZATION, Self::header_value(format!("Bearer {token}")));
        }
        headers
    }

    pub(crate) async fn post_json<T: serde::Serialize>(
        &self,
        endpoint: &str,
        body: &T,
        timeout: Duration,
    ) -> Result<ApiResponse> {
        let data = serde_json::to_vec(body)?;
        let base = ensure_trailing_slash(&self.base_url().await);
        let url = Url::parse(&base)?.join(endpoint)?;
        let resp = self
            .inner
            .http
            .post(url)
            .timeout(timeout)
            .headers(self.build_headers(data.len()).await)
            .body(data)
            .send()
            .await?;
        api_response_from_reqwest(resp).await
    }

    pub(crate) async fn get_raw_url(
        &self,
        raw_url: &str,
        timeout: Duration,
    ) -> Result<ApiResponse> {
        let resp = self
            .inner
            .http
            .get(raw_url)
            .timeout(timeout)
            .headers(self.common_headers())
            .send()
            .await?;
        api_response_from_reqwest(resp).await
    }

    pub async fn get_updates(
        &self,
        get_updates_buf: &str,
        timeout_ms: Option<i64>,
    ) -> Result<GetUpdatesResp> {
        let timeout = timeout_ms
            .filter(|v| *v > 0)
            .map(|v| Duration::from_millis(v as u64))
            .unwrap_or(DEFAULT_LONG_POLL_TIMEOUT);
        let req = GetUpdatesReq {
            get_updates_buf: get_updates_buf.to_owned(),
            base_info: Some(self.build_base_info()),
        };
        let api_resp = match self.post_json("ilink/bot/getupdates", &req, timeout).await {
            Ok(resp) => resp,
            Err(IlinkError::Reqwest(err)) if err.is_timeout() => {
                return Ok(GetUpdatesResp {
                    ret: 0,
                    msgs: Vec::new(),
                    get_updates_buf: get_updates_buf.to_owned(),
                    ..Default::default()
                });
            }
            Err(err) => return Err(err),
        };
        let mut resp: GetUpdatesResp = serde_json::from_slice(&api_resp.body)?;
        resp.raw_response = Some(api_resp);
        Ok(resp)
    }

    pub async fn send_message(&self, mut msg: SendMessageReq) -> Result<()> {
        msg.base_info = Some(self.build_base_info());
        self.post_json("ilink/bot/sendmessage", &msg, DEFAULT_API_TIMEOUT)
            .await?;
        Ok(())
    }

    pub async fn send_text(&self, to: &str, text: &str, context_token: &str) -> Result<String> {
        let client_id = generate_client_id();
        self.send_message(SendMessageReq {
            msg: Some(WeixinMessage {
                to_user_id: to.to_owned(),
                client_id: client_id.clone(),
                message_type: MessageType::Bot,
                message_state: MessageState::Finish,
                context_token: context_token.to_owned(),
                item_list: vec![MessageItem {
                    item_type: MessageItemType::Text,
                    text_item: Some(TextItem {
                        text: text.to_owned(),
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        })
        .await?;
        Ok(client_id)
    }

    pub async fn get_config(&self, user_id: &str, context_token: &str) -> Result<GetConfigResp> {
        let req = GetConfigReq {
            ilink_user_id: user_id.to_owned(),
            context_token: context_token.to_owned(),
            base_info: Some(self.build_base_info()),
        };
        let api_resp = self
            .post_json("ilink/bot/getconfig", &req, DEFAULT_CONFIG_TIMEOUT)
            .await?;
        let mut resp: GetConfigResp = serde_json::from_slice(&api_resp.body)?;
        resp.raw_response = Some(api_resp);
        Ok(resp)
    }

    pub async fn send_typing(
        &self,
        user_id: &str,
        typing_ticket: &str,
        status: TypingStatus,
    ) -> Result<()> {
        let req = SendTypingReq {
            ilink_user_id: user_id.to_owned(),
            typing_ticket: typing_ticket.to_owned(),
            status,
            base_info: Some(self.build_base_info()),
        };
        self.post_json("ilink/bot/sendtyping", &req, DEFAULT_CONFIG_TIMEOUT)
            .await?;
        Ok(())
    }

    pub async fn get_upload_url(&self, mut req: GetUploadUrlReq) -> Result<GetUploadUrlResp> {
        req.base_info = Some(self.build_base_info());
        let api_resp = self
            .post_json("ilink/bot/getuploadurl", &req, DEFAULT_API_TIMEOUT)
            .await?;
        let mut resp: GetUploadUrlResp = serde_json::from_slice(&api_resp.body)?;
        resp.raw_response = Some(api_resp);
        Ok(resp)
    }

    pub fn set_context_token(&self, user_id: impl Into<String>, token: impl Into<String>) {
        self.inner
            .context_tokens
            .insert(user_id.into(), token.into());
    }

    pub fn get_context_token(&self, user_id: &str) -> Option<String> {
        self.inner
            .context_tokens
            .get(user_id)
            .map(|v| v.value().clone())
    }

    pub async fn push(&self, to: &str, text: &str) -> Result<String> {
        let token = self
            .get_context_token(to)
            .ok_or(IlinkError::NoContextToken)?;
        self.send_text(to, text, &token).await
    }
}

async fn api_response_from_reqwest(resp: reqwest::Response) -> Result<ApiResponse> {
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp.bytes().await?.to_vec();
    let api_resp = ApiResponse {
        status: status.as_u16(),
        headers,
        body,
    };
    if !status.is_success() {
        return Err(IlinkError::Http {
            status: api_resp.status,
            body: String::from_utf8_lossy(&api_resp.body).into_owned(),
        });
    }
    Ok(api_resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[tokio::test]
    async fn send_text_serializes_from_user_id() {
        let client_id = generate_client_id();
        let req = SendMessageReq {
            msg: Some(WeixinMessage {
                to_user_id: "user-1".into(),
                client_id,
                message_type: MessageType::Bot,
                message_state: MessageState::Finish,
                context_token: "ctx".into(),
                item_list: vec![MessageItem {
                    item_type: MessageItemType::Text,
                    text_item: Some(TextItem { text: "hi".into() }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            base_info: Some(BaseInfo {
                channel_version: ILINK_CHANNEL_VERSION.into(),
            }),
        };
        let value: Value = serde_json::to_value(req).unwrap();
        assert!(
            value["msg"]
                .as_object()
                .unwrap()
                .contains_key("from_user_id")
        );
    }

    #[tokio::test]
    async fn context_token_cache() {
        let client = Client::new("");
        assert_eq!(client.get_context_token("u1"), None);
        client.set_context_token("u1", "ct1");
        assert_eq!(client.get_context_token("u1"), Some("ct1".into()));
    }
}
