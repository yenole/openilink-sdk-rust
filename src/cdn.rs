use crate::client::Client;
use crate::error::{IlinkError, Result};
use crate::types::{CdnMedia, GetUploadUrlReq, UploadMediaType, UploadResult};
use aes::Aes128;
use base64::Engine;
use cipher::{BlockDecrypt, BlockEncrypt, KeyInit, generic_array::GenericArray};
use md5::{Digest, Md5};
use rand::RngCore;
use reqwest::header::CONTENT_TYPE;
use std::time::Duration;
use tokio::time::sleep;
use url::form_urlencoded::byte_serialize;

const BLOCK_SIZE: usize = 16;
const UPLOAD_MAX_RETRIES: usize = 3;
pub(crate) const DEFAULT_CDN_TIMEOUT: Duration = Duration::from_secs(60);

pub fn pkcs7_pad(data: &[u8], block_size: usize) -> Vec<u8> {
    let pad = block_size - data.len() % block_size;
    let mut out = Vec::with_capacity(data.len() + pad);
    out.extend_from_slice(data);
    out.extend(std::iter::repeat(pad as u8).take(pad));
    out
}

pub fn pkcs7_unpad(data: &[u8]) -> Result<Vec<u8>> {
    if data.is_empty() {
        return Err(IlinkError::Crypto("pkcs7 unpad: empty data".into()));
    }
    let pad = *data.last().unwrap() as usize;
    if pad == 0 || pad > BLOCK_SIZE || pad > data.len() {
        return Err(IlinkError::Crypto(format!(
            "pkcs7 unpad: invalid padding {pad}"
        )));
    }
    if data[data.len() - pad..].iter().any(|b| *b as usize != pad) {
        return Err(IlinkError::Crypto(
            "pkcs7 unpad: inconsistent padding".into(),
        ));
    }
    Ok(data[..data.len() - pad].to_vec())
}

pub fn encrypt_aes_ecb(plaintext: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    if key.len() != BLOCK_SIZE {
        return Err(IlinkError::Crypto("aes key must be 16 bytes".into()));
    }
    let cipher = Aes128::new_from_slice(key).map_err(|e| IlinkError::Crypto(e.to_string()))?;
    let mut out = pkcs7_pad(plaintext, BLOCK_SIZE);
    for block in out.chunks_exact_mut(BLOCK_SIZE) {
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
    }
    Ok(out)
}

pub fn decrypt_aes_ecb(ciphertext: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    if key.len() != BLOCK_SIZE {
        return Err(IlinkError::Crypto("aes key must be 16 bytes".into()));
    }
    if ciphertext.len() % BLOCK_SIZE != 0 {
        return Err(IlinkError::Crypto(
            "ciphertext not multiple of block size".into(),
        ));
    }
    let cipher = Aes128::new_from_slice(key).map_err(|e| IlinkError::Crypto(e.to_string()))?;
    let mut out = ciphertext.to_vec();
    for block in out.chunks_exact_mut(BLOCK_SIZE) {
        cipher.decrypt_block(GenericArray::from_mut_slice(block));
    }
    pkcs7_unpad(&out)
}

pub fn aes_ecb_padded_size(plaintext_size: usize) -> usize {
    ((plaintext_size + 1 + BLOCK_SIZE - 1) / BLOCK_SIZE) * BLOCK_SIZE
}

fn escape(s: &str) -> String {
    byte_serialize(s.as_bytes()).collect()
}

pub fn build_cdn_download_url(cdn_base_url: &str, encrypted_query_param: &str) -> String {
    format!(
        "{cdn_base_url}/download?encrypted_query_param={}",
        escape(encrypted_query_param)
    )
}

pub fn build_cdn_upload_url(cdn_base_url: &str, upload_param: &str, filekey: &str) -> String {
    format!(
        "{cdn_base_url}/upload?encrypted_query_param={}&filekey={}",
        escape(upload_param),
        escape(filekey)
    )
}

pub fn parse_aes_key(aes_key_base64: &str) -> Result<Vec<u8>> {
    let decoded = decode_base64_flexible(aes_key_base64)
        .map_err(|e| IlinkError::Crypto(format!("decode aes_key: {e}")))?;
    if decoded.len() == 16 {
        return Ok(decoded);
    }
    if decoded.len() == 32 && decoded.iter().all(u8::is_ascii_hexdigit) {
        return hex::decode(decoded)
            .map_err(|e| IlinkError::Crypto(format!("decode hex aes_key: {e}")));
    }
    Err(IlinkError::Crypto(format!(
        "aes_key must decode to 16 raw bytes or 32-char hex, got {} bytes",
        decoded.len()
    )))
}

pub fn decode_base64_flexible(s: &str) -> std::result::Result<Vec<u8>, String> {
    let engines = [
        &base64::engine::general_purpose::STANDARD,
        &base64::engine::general_purpose::STANDARD_NO_PAD,
        &base64::engine::general_purpose::URL_SAFE,
        &base64::engine::general_purpose::URL_SAFE_NO_PAD,
    ];
    for engine in engines {
        if let Ok(bytes) = engine.decode(s) {
            return Ok(bytes);
        }
    }
    Err(format!("invalid base64: {s:?}"))
}

pub(crate) fn media_aes_key(hex_key: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(hex_key.as_bytes())
}

impl Client {
    pub async fn upload_file(
        &self,
        plaintext: &[u8],
        to_user_id: &str,
        media_type: UploadMediaType,
    ) -> Result<UploadResult> {
        let raw_size = plaintext.len() as i64;
        let raw_md5 = hex::encode(Md5::digest(plaintext));
        let file_size = aes_ecb_padded_size(plaintext.len()) as i64;
        let filekey = random_hex(16);
        let mut aes_key = [0_u8; 16];
        rand::thread_rng().fill_bytes(&mut aes_key);

        let upload_resp = self
            .get_upload_url(GetUploadUrlReq {
                filekey: filekey.clone(),
                media_type: media_type as i32,
                to_user_id: to_user_id.to_owned(),
                rawsize: raw_size,
                rawfilemd5: raw_md5,
                filesize: file_size,
                no_need_thumb: true,
                aeskey: hex::encode(aes_key),
                ..Default::default()
            })
            .await?;
        if upload_resp.ret != 0 {
            return Err(IlinkError::api(upload_resp.ret, 0, upload_resp.errmsg));
        }

        let cdn_url = if !upload_resp.upload_full_url.trim().is_empty() {
            upload_resp.upload_full_url.trim().to_owned()
        } else if !upload_resp.upload_param.is_empty() {
            build_cdn_upload_url(&self.cdn_base_url(), &upload_resp.upload_param, &filekey)
        } else {
            return Err(IlinkError::InvalidResponse(
                "getUploadUrl returned no upload URL (need upload_full_url or upload_param)".into(),
            ));
        };

        let ciphertext = encrypt_aes_ecb(plaintext, &aes_key)?;
        let download_param = self.upload_to_cdn(&cdn_url, &ciphertext).await?;

        Ok(UploadResult {
            file_key: filekey,
            download_encrypted_query_param: download_param,
            aes_key: hex::encode(aes_key),
            file_size: raw_size,
            ciphertext_size: ciphertext.len() as i64,
        })
    }

    async fn upload_to_cdn(&self, cdn_url: &str, ciphertext: &[u8]) -> Result<String> {
        let mut last_err = None;
        for attempt in 1..=UPLOAD_MAX_RETRIES {
            match self.do_upload(cdn_url, ciphertext).await {
                Ok(param) => return Ok(param),
                Err(err) => {
                    if matches!(
                        err,
                        IlinkError::Http {
                            status: 400..=499,
                            ..
                        }
                    ) {
                        return Err(err);
                    }
                    last_err = Some(err);
                    if attempt < UPLOAD_MAX_RETRIES {
                        sleep(Duration::from_secs(2)).await;
                    }
                }
            }
        }
        Err(IlinkError::InvalidResponse(format!(
            "cdn upload failed after {UPLOAD_MAX_RETRIES} attempts: {}",
            last_err.unwrap()
        )))
    }

    async fn do_upload(&self, cdn_url: &str, body: &[u8]) -> Result<String> {
        let resp = self
            .http_client()
            .post(cdn_url)
            .timeout(DEFAULT_CDN_TIMEOUT)
            .header(CONTENT_TYPE, "application/octet-stream")
            .body(body.to_vec())
            .send()
            .await?;
        let status = resp.status();
        let headers = resp.headers().clone();
        if status != reqwest::StatusCode::OK {
            let body = resp.text().await.unwrap_or_default();
            let msg = headers
                .get("x-error-message")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
                .filter(|v| !v.is_empty())
                .unwrap_or(body);
            return Err(IlinkError::Http {
                status: status.as_u16(),
                body: msg,
            });
        }
        let download_param = headers
            .get("x-encrypted-param")
            .and_then(|v| v.to_str().ok())
            .filter(|v| !v.is_empty())
            .ok_or_else(|| {
                IlinkError::InvalidResponse("cdn response missing x-encrypted-param header".into())
            })?;
        Ok(download_param.to_owned())
    }

    pub async fn download_media(&self, media: &CdnMedia) -> Result<Vec<u8>> {
        let key = parse_aes_key(&media.aes_key)?;
        let url = self.resolve_cdn_download_url(media)?;
        let resp = self.get_raw_url(&url, DEFAULT_CDN_TIMEOUT).await?;
        decrypt_aes_ecb(&resp.body, &key)
            .map_err(|e| IlinkError::Crypto(format!("cdn decrypt: {e}")))
    }

    pub async fn download_media_raw(&self, media: &CdnMedia) -> Result<Vec<u8>> {
        let url = self.resolve_cdn_download_url(media)?;
        Ok(self.get_raw_url(&url, DEFAULT_CDN_TIMEOUT).await?.body)
    }

    pub(crate) fn resolve_cdn_download_url(&self, media: &CdnMedia) -> Result<String> {
        if !media.full_url.is_empty() {
            return Ok(media.full_url.clone());
        }
        if !media.encrypt_query_param.is_empty() {
            return Ok(build_cdn_download_url(
                &self.cdn_base_url(),
                &media.encrypt_query_param,
            ));
        }
        Err(IlinkError::InvalidResponse(
            "cdn media has no full_url or encrypt_query_param".into(),
        ))
    }
}

fn random_hex(n: usize) -> String {
    let mut bytes = vec![0_u8; n];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn aes_round_trip() {
        let key = [1_u8; 16];
        for data in [&b""[..], &b"hello"[..], &[42_u8; 16][..], &[7_u8; 37][..]] {
            let encrypted = encrypt_aes_ecb(data, &key).unwrap();
            assert_eq!(encrypted.len() % 16, 0);
            assert_eq!(decrypt_aes_ecb(&encrypted, &key).unwrap(), data);
        }
    }

    #[test]
    fn padded_size_matches_go() {
        assert_eq!(aes_ecb_padded_size(0), 16);
        assert_eq!(aes_ecb_padded_size(1), 16);
        assert_eq!(aes_ecb_padded_size(16), 32);
        assert_eq!(aes_ecb_padded_size(32), 48);
    }

    #[test]
    fn parses_key_formats() {
        let raw = [3_u8; 16];
        let raw_b64 = base64::engine::general_purpose::STANDARD.encode(raw);
        assert_eq!(parse_aes_key(&raw_b64).unwrap(), raw);

        let hex = hex::encode(raw);
        let hex_b64 = base64::engine::general_purpose::STANDARD.encode(hex.as_bytes());
        assert_eq!(parse_aes_key(&hex_b64).unwrap(), raw);
    }

    #[test]
    fn builds_urls() {
        assert_eq!(
            build_cdn_download_url("https://cdn.example.com/c2c", "abc=123&foo"),
            "https://cdn.example.com/c2c/download?encrypted_query_param=abc%3D123%26foo"
        );
        assert_eq!(
            build_cdn_upload_url("https://cdn.example.com/c2c", "param=1", "key123"),
            "https://cdn.example.com/c2c/upload?encrypted_query_param=param%3D1&filekey=key123"
        );
    }
}
