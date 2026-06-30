use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

pub const DEFAULT_BASE_URL: &str = "https://ilinkai.weixin.qq.com";
pub const DEFAULT_CDN_BASE_URL: &str = "https://novac2c.cdn.weixin.qq.com/c2c";
pub const DEFAULT_BOT_TYPE: &str = "3";
pub const ILINK_APP_ID: &str = "bot";
pub const ILINK_CHANNEL_VERSION: &str = "2.1.6";

#[derive(Debug, Clone)]
pub struct ApiResponse {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BaseInfo {
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub channel_version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum UploadMediaType {
    #[default]
    None = 0,
    Image = 1,
    Video = 2,
    File = 3,
    Voice = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum MessageType {
    #[default]
    None = 0,
    User = 1,
    Bot = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum MessageItemType {
    #[default]
    None = 0,
    Text = 1,
    Image = 2,
    Voice = 3,
    File = 4,
    Video = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum MessageState {
    #[default]
    New = 0,
    Generating = 1,
    Finish = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum TypingStatus {
    #[default]
    None = 0,
    Typing = 1,
    CancelTyping = 2,
}

pub const ENCRYPT_AES_128_ECB: i32 = 1;

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn is_zero_i64(v: &i64) -> bool {
    *v == 0
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    v == &T::default()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetUploadUrlReq {
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub filekey: String,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub media_type: i32,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub to_user_id: String,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub rawsize: i64,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub rawfilemd5: String,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub filesize: i64,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub thumb_rawsize: i64,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub thumb_rawfilemd5: String,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub thumb_filesize: i64,
    #[serde(skip_serializing_if = "is_false", default)]
    pub no_need_thumb: bool,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub aeskey: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub base_info: Option<BaseInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetUploadUrlResp {
    #[serde(skip)]
    pub raw_response: Option<ApiResponse>,
    #[serde(default)]
    pub ret: i32,
    #[serde(default)]
    pub errmsg: String,
    #[serde(default)]
    pub upload_param: String,
    #[serde(default)]
    pub thumb_upload_param: String,
    #[serde(default)]
    pub upload_full_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CdnMedia {
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub encrypt_query_param: String,
    #[serde(rename = "aes_key", skip_serializing_if = "String::is_empty", default)]
    pub aes_key: String,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub encrypt_type: i32,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub full_url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TextItem {
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImageItem {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub media: Option<CdnMedia>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub thumb_media: Option<CdnMedia>,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub aeskey: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub url: String,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub mid_size: i64,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub thumb_size: i64,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub thumb_height: i32,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub thumb_width: i32,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub hd_size: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize_repr, Deserialize_repr)]
#[repr(i32)]
pub enum VoiceFormat {
    Unknown = -1,
    #[default]
    Amr = 0,
    Speex = 1,
    Mp3 = 2,
    Wave = 3,
    Silk = 4,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VoiceItem {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub media: Option<CdnMedia>,
    #[serde(skip_serializing_if = "is_default", default)]
    pub encode_type: VoiceFormat,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub bits_per_sample: i32,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub sample_rate: i32,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub playtime: i32,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileItem {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub media: Option<CdnMedia>,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub file_name: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub md5: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub len: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VideoItem {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub media: Option<CdnMedia>,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub video_size: i64,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub play_length: i32,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub video_md5: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub thumb_media: Option<CdnMedia>,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub thumb_size: i64,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub thumb_height: i32,
    #[serde(skip_serializing_if = "is_zero_i32", default)]
    pub thumb_width: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RefMessage {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub message_item: Option<Box<MessageItem>>,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub title: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MessageItem {
    #[serde(rename = "type", skip_serializing_if = "is_default", default)]
    pub item_type: MessageItemType,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub create_time_ms: i64,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub update_time_ms: i64,
    #[serde(skip_serializing_if = "is_false", default)]
    pub is_completed: bool,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub msg_id: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub ref_msg: Option<RefMessage>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub text_item: Option<TextItem>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub image_item: Option<ImageItem>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub voice_item: Option<VoiceItem>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub file_item: Option<FileItem>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub video_item: Option<VideoItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WeixinMessage {
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub seq: i64,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub message_id: i64,
    #[serde(default)]
    pub from_user_id: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub to_user_id: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub client_id: String,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub create_time_ms: i64,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub update_time_ms: i64,
    #[serde(skip_serializing_if = "is_zero_i64", default)]
    pub delete_time_ms: i64,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub session_id: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub group_id: String,
    #[serde(skip_serializing_if = "is_default", default)]
    pub message_type: MessageType,
    #[serde(skip_serializing_if = "is_default", default)]
    pub message_state: MessageState,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub item_list: Vec<MessageItem>,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub context_token: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetUpdatesReq {
    pub get_updates_buf: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub base_info: Option<BaseInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetUpdatesResp {
    #[serde(skip)]
    pub raw_response: Option<ApiResponse>,
    #[serde(default)]
    pub ret: i32,
    #[serde(default)]
    pub errcode: i32,
    #[serde(default)]
    pub errmsg: String,
    #[serde(default)]
    pub msgs: Vec<WeixinMessage>,
    #[serde(default)]
    pub get_updates_buf: String,
    #[serde(default)]
    pub sync_buf: String,
    #[serde(default)]
    pub longpolling_timeout_ms: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SendMessageReq {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub msg: Option<WeixinMessage>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub base_info: Option<BaseInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SendTypingReq {
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub ilink_user_id: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub typing_ticket: String,
    #[serde(skip_serializing_if = "is_default", default)]
    pub status: TypingStatus,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub base_info: Option<BaseInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetConfigReq {
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub ilink_user_id: String,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub context_token: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub base_info: Option<BaseInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GetConfigResp {
    #[serde(skip)]
    pub raw_response: Option<ApiResponse>,
    #[serde(default)]
    pub ret: i32,
    #[serde(default)]
    pub errmsg: String,
    #[serde(default)]
    pub typing_ticket: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QrCodeResponse {
    #[serde(skip)]
    pub raw_response: Option<ApiResponse>,
    #[serde(default)]
    pub qrcode: String,
    #[serde(default)]
    pub qrcode_img_content: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QrStatusResponse {
    #[serde(skip)]
    pub raw_response: Option<ApiResponse>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub bot_token: String,
    #[serde(default)]
    pub ilink_bot_id: String,
    #[serde(default)]
    pub baseurl: String,
    #[serde(default)]
    pub ilink_user_id: String,
    #[serde(default)]
    pub redirect_host: String,
}

#[derive(Debug, Clone, Default)]
pub struct LoginResult {
    pub connected: bool,
    pub bot_token: String,
    pub bot_id: String,
    pub base_url: String,
    pub user_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct UploadResult {
    pub file_key: String,
    pub download_encrypted_query_param: String,
    pub aes_key: String,
    pub file_size: i64,
    pub ciphertext_size: i64,
}
