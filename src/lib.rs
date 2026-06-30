//! Rust SDK for the Weixin iLink Bot API.

pub mod auth;
pub mod cdn;
pub mod client;
pub mod error;
pub mod helpers;
pub mod media;
pub mod mime;
pub mod monitor;
pub mod types;
pub mod voice;

pub use auth::LoginCallbacks;
pub use client::{Client, ClientBuilder};
pub use error::{IlinkError, Result};
pub use helpers::{extract_text, is_media_item};
pub use monitor::MonitorOptions;
pub use types::*;
pub use voice::{SilkDecoder, build_wav};
