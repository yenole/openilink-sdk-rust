use thiserror::Error;

pub type Result<T> = std::result::Result<T, IlinkError>;

#[derive(Debug, Error)]
pub enum IlinkError {
    #[error("ilink: api error ret={ret} errcode={errcode} errmsg={errmsg}")]
    Api {
        ret: i32,
        errcode: i32,
        errmsg: String,
    },

    #[error("ilink: http {status}: {body}")]
    Http { status: u16, body: String },

    #[error("ilink: no cached context token; user must send a message first")]
    NoContextToken,

    #[error("ilink: json: {0}")]
    Json(#[from] serde_json::Error),

    #[error("ilink: http client: {0}")]
    Reqwest(#[from] reqwest::Error),

    #[error("ilink: url: {0}")]
    Url(#[from] url::ParseError),

    #[error("ilink: crypto: {0}")]
    Crypto(String),

    #[error("ilink: invalid response: {0}")]
    InvalidResponse(String),

    #[error("ilink: cancelled")]
    Cancelled,
}

impl IlinkError {
    pub fn api(ret: i32, errcode: i32, errmsg: impl Into<String>) -> Self {
        Self::Api {
            ret,
            errcode,
            errmsg: errmsg.into(),
        }
    }

    pub fn is_session_expired(&self) -> bool {
        matches!(
            self,
            Self::Api { ret: -14, .. } | Self::Api { errcode: -14, .. }
        )
    }
}
