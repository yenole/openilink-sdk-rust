use crate::cdn::media_aes_key;
use crate::error::Result;
use crate::mime::{is_image_mime, is_video_mime, mime_from_filename};
use crate::types::*;
use crate::{Client, helpers::generate_client_id};
use std::path::Path;

impl Client {
    pub async fn send_image(
        &self,
        to: &str,
        context_token: &str,
        uploaded: &UploadResult,
    ) -> Result<String> {
        let client_id = generate_client_id();
        self.send_message(SendMessageReq {
            msg: Some(WeixinMessage {
                to_user_id: to.to_owned(),
                client_id: client_id.clone(),
                message_type: MessageType::Bot,
                message_state: MessageState::Finish,
                context_token: context_token.to_owned(),
                item_list: vec![MessageItem {
                    item_type: MessageItemType::Image,
                    image_item: Some(ImageItem {
                        media: Some(CdnMedia {
                            encrypt_query_param: uploaded.download_encrypted_query_param.clone(),
                            aes_key: media_aes_key(&uploaded.aes_key),
                            encrypt_type: ENCRYPT_AES_128_ECB,
                            ..Default::default()
                        }),
                        mid_size: uploaded.ciphertext_size,
                        ..Default::default()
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

    pub async fn send_video(
        &self,
        to: &str,
        context_token: &str,
        uploaded: &UploadResult,
    ) -> Result<String> {
        let client_id = generate_client_id();
        self.send_message(SendMessageReq {
            msg: Some(WeixinMessage {
                to_user_id: to.to_owned(),
                client_id: client_id.clone(),
                message_type: MessageType::Bot,
                message_state: MessageState::Finish,
                context_token: context_token.to_owned(),
                item_list: vec![MessageItem {
                    item_type: MessageItemType::Video,
                    video_item: Some(VideoItem {
                        media: Some(CdnMedia {
                            encrypt_query_param: uploaded.download_encrypted_query_param.clone(),
                            aes_key: media_aes_key(&uploaded.aes_key),
                            encrypt_type: ENCRYPT_AES_128_ECB,
                            ..Default::default()
                        }),
                        video_size: uploaded.ciphertext_size,
                        ..Default::default()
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

    pub async fn send_file_attachment(
        &self,
        to: &str,
        context_token: &str,
        file_name: &str,
        uploaded: &UploadResult,
    ) -> Result<String> {
        let client_id = generate_client_id();
        self.send_message(SendMessageReq {
            msg: Some(WeixinMessage {
                to_user_id: to.to_owned(),
                client_id: client_id.clone(),
                message_type: MessageType::Bot,
                message_state: MessageState::Finish,
                context_token: context_token.to_owned(),
                item_list: vec![MessageItem {
                    item_type: MessageItemType::File,
                    file_item: Some(FileItem {
                        media: Some(CdnMedia {
                            encrypt_query_param: uploaded.download_encrypted_query_param.clone(),
                            aes_key: media_aes_key(&uploaded.aes_key),
                            encrypt_type: ENCRYPT_AES_128_ECB,
                            ..Default::default()
                        }),
                        file_name: file_name.to_owned(),
                        len: uploaded.file_size.to_string(),
                        ..Default::default()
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

    pub async fn send_media_file(
        &self,
        to: &str,
        context_token: &str,
        data: &[u8],
        file_name: &str,
        caption: Option<&str>,
    ) -> Result<()> {
        let mime = mime_from_filename(file_name);
        let media_type = if is_video_mime(mime) {
            UploadMediaType::Video
        } else if is_image_mime(mime) {
            UploadMediaType::Image
        } else {
            UploadMediaType::File
        };
        let uploaded = self.upload_file(data, to, media_type).await?;
        if let Some(caption) = caption.filter(|v| !v.is_empty()) {
            self.send_text(to, caption, context_token).await?;
        }
        if is_video_mime(mime) {
            self.send_video(to, context_token, &uploaded).await?;
        } else if is_image_mime(mime) {
            self.send_image(to, context_token, &uploaded).await?;
        } else {
            let basename = Path::new(file_name)
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or(file_name);
            self.send_file_attachment(to, context_token, basename, &uploaded)
                .await?;
        }
        Ok(())
    }
}
