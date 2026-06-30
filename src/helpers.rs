use crate::types::{MessageItem, MessageItemType, WeixinMessage};
use base64::Engine;
use rand::RngCore;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn encode_client_version(version: &str) -> u32 {
    let mut parts = version.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let major = parts.next().unwrap_or(0) & 0xff;
    let minor = parts.next().unwrap_or(0) & 0xff;
    let patch = parts.next().unwrap_or(0) & 0xff;
    (major << 16) | (minor << 8) | patch
}

pub fn ensure_trailing_slash(url: &str) -> String {
    if url.ends_with('/') {
        url.to_owned()
    } else {
        format!("{url}/")
    }
}

pub fn random_wechat_uin() -> String {
    let n = rand::random::<u32>();
    base64::engine::general_purpose::STANDARD.encode(n.to_string())
}

pub fn generate_client_id() -> String {
    let mut bytes = [0_u8; 4];
    rand::thread_rng().fill_bytes(&mut bytes);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!("openclaw-weixin:{millis}-{}", hex::encode(bytes))
}

pub fn is_media_item(item: &MessageItem) -> bool {
    matches!(
        item.item_type,
        MessageItemType::Image
            | MessageItemType::Video
            | MessageItemType::File
            | MessageItemType::Voice
    )
}

pub fn extract_text(msg: &WeixinMessage) -> String {
    for item in &msg.item_list {
        if item.item_type == MessageItemType::Text {
            if let Some(text_item) = &item.text_item {
                let mut text = text_item.text.clone();
                if let Some(ref_msg) = &item.ref_msg {
                    if let Some(ref_item) = &ref_msg.message_item {
                        if !is_media_item(ref_item) {
                            let ref_body = ref_item
                                .text_item
                                .as_ref()
                                .map(|v| v.text.as_str())
                                .unwrap_or("");
                            if !ref_msg.title.is_empty() || !ref_body.is_empty() {
                                text =
                                    format!("[引用: {} | {}]\n{}", ref_msg.title, ref_body, text);
                            }
                        }
                    }
                }
                return text;
            }
        }
    }

    for item in &msg.item_list {
        if item.item_type == MessageItemType::Voice {
            if let Some(voice_item) = &item.voice_item {
                if !voice_item.text.is_empty() {
                    return voice_item.text.clone();
                }
            }
        }
    }

    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{RefMessage, TextItem, VoiceItem};

    #[test]
    fn encodes_client_version() {
        assert_eq!(encode_client_version("2.1.6"), 131334);
        assert_eq!(encode_client_version("1.0.11"), 65547);
    }

    #[test]
    fn extracts_text_with_quote() {
        let msg = WeixinMessage {
            item_list: vec![MessageItem {
                item_type: MessageItemType::Text,
                text_item: Some(TextItem {
                    text: "我的回复".into(),
                }),
                ref_msg: Some(RefMessage {
                    title: "张三".into(),
                    message_item: Some(Box::new(MessageItem {
                        item_type: MessageItemType::Text,
                        text_item: Some(TextItem {
                            text: "原始消息".into(),
                        }),
                        ..Default::default()
                    })),
                }),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(extract_text(&msg), "[引用: 张三 | 原始消息]\n我的回复");
    }

    #[test]
    fn text_is_prioritized_over_voice() {
        let msg = WeixinMessage {
            item_list: vec![
                MessageItem {
                    item_type: MessageItemType::Voice,
                    voice_item: Some(VoiceItem {
                        text: "voice".into(),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                MessageItem {
                    item_type: MessageItemType::Text,
                    text_item: Some(TextItem {
                        text: "text".into(),
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        assert_eq!(extract_text(&msg), "text");
    }
}
