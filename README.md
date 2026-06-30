# openilink-sdk-rust

微信 [iLink Bot API](https://ilinkai.weixin.qq.com) 的异步 Rust SDK。

当前仓库是纯 Rust crate。SDK 提供扫码登录、长轮询收消息、文本与媒体发送、CDN 加密上传下载、语音解码扩展点等能力。

## 功能

- 扫码登录：支持二维码、已扫码、二维码过期回调
- 消息监听：长轮询、动态超时、取消、错误重试和退避
- 文本消息：发送文本、提取文本、支持引用消息文本拼接
- 主动推送：自动缓存用户 `context_token`，支持 `push`
- 媒体消息：图片、视频、文件上传和发送
- CDN：AES-128-ECB 加密上传和解密下载
- 语音：可插拔 SILK 解码器，下载后封装为 WAV
- 配置接口：获取 Bot 配置、发送输入状态
- 错误处理：统一 `IlinkError`，区分 API、HTTP、网络、JSON、加解密等错误

## 安装

当前 crate 名称：`openilink-sdk-rust`。

如果作为本地依赖使用：

```toml
[dependencies]
openilink-sdk-rust = { path = "../openilink-sdk-rust" }
```

如果通过 Git 使用：

```toml
[dependencies]
openilink-sdk-rust = { git = "https://github.com/yenole/openilink-sdk-rust" }
```

Rust 代码中的 crate 导入名使用下划线：

```rust
use openilink_sdk_rust::Client;
```

## 运行示例

仓库内置了一个最小文本 echo bot：

```bash
cargo run --example echo_bot
```

示例会完成扫码登录，监听用户消息，并自动回复 `echo: 原文`。监听游标会保存到系统临时目录中的 `openilink-echo-bot-sync.dat`。

## 快速开始

```rust
use openilink_sdk_rust::{Client, IlinkError, LoginCallbacks, MonitorOptions, extract_text};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> openilink_sdk_rust::Result<()> {
    let client = Client::new("");

    let login = client
        .login_with_qr(Some(LoginCallbacks {
            on_qrcode: Some(Arc::new(|img| {
                println!("请用微信扫码:\n{img}");
            })),
            on_scanned: Some(Arc::new(|| {
                println!("已扫码，请在微信上确认...");
            })),
            on_expired: Some(Arc::new(|attempt, max| {
                println!("二维码过期，正在刷新 ({attempt}/{max})...");
            })),
        }))
        .await?;

    if !login.connected {
        eprintln!("登录失败: {}", login.message);
        return Ok(());
    }

    let cancel = CancellationToken::new();
    let signal_cancel = cancel.clone();
    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        signal_cancel.cancel();
    });

    let result = client
        .monitor(
            cancel,
            |msg| {
                let client = client.clone();
                async move {
                    let text = extract_text(&msg);
                    if text.is_empty() {
                        return;
                    }

                    if let Err(err) = client
                        .send_text(&msg.from_user_id, &format!("收到: {text}"), &msg.context_token)
                        .await
                    {
                        eprintln!("回复失败: {err}");
                    }
                }
            },
            MonitorOptions::default(),
        )
        .await;

    match result {
        Err(IlinkError::Cancelled) => Ok(()),
        other => other,
    }
}
```

## 创建客户端

默认配置：

```rust
let client = Client::new(token);
```

自定义配置：

```rust
let client = Client::builder()
    .token(token)
    .base_url("https://ilinkai.weixin.qq.com")
    .cdn_base_url("https://novac2c.cdn.weixin.qq.com/c2c")
    .bot_type("3")
    .version("2.1.6")
    .route_tag("my-route-tag")
    .build();
```

注入自定义 HTTP client：

```rust
let http = reqwest::Client::builder().build()?;

let client = Client::builder()
    .token(token)
    .http_client(http)
    .build();
```

配置 SILK 解码器：

```rust
let client = Client::builder()
    .token(token)
    .silk_decoder(|silk_data: &[u8], sample_rate: i32| {
        // 调用你选择的 SILK 解码库，返回 PCM bytes。
        let _ = (silk_data, sample_rate);
        Ok(Vec::new())
    })
    .build();
```

## 扫码登录

```rust
let result = client
    .login_with_qr(Some(LoginCallbacks {
        on_qrcode: Some(Arc::new(|img_content| {
            println!("{img_content}");
        })),
        on_scanned: Some(Arc::new(|| {
            println!("用户已扫码");
        })),
        on_expired: Some(Arc::new(|attempt, max| {
            println!("二维码过期: {attempt}/{max}");
        })),
    }))
    .await?;

if result.connected {
    println!("BotID={} UserID={}", result.bot_id, result.user_id);
}
```

登录成功后，SDK 会自动更新客户端内部的 token 和 base URL。

## 监听消息

```rust
use openilink_sdk_rust::{MonitorOptions, extract_text};
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

let cancel = CancellationToken::new();

client
    .monitor(
        cancel,
        |msg| async move {
            let text = extract_text(&msg);
            println!("from={} text={}", msg.from_user_id, text);
        },
        MonitorOptions {
            initial_buf: saved_buf,
            on_buf_update: Some(Arc::new(|buf| {
                let _ = std::fs::write("sync_buf.dat", buf);
            })),
            on_error: Some(Arc::new(|err| {
                eprintln!("monitor error: {err}");
            })),
            on_session_expired: Some(Arc::new(|| {
                eprintln!("session expired");
            })),
            ..Default::default()
        },
    )
    .await?;
```

`monitor` 收到消息后会自动缓存 `msg.from_user_id -> msg.context_token`。后续可以用 `push` 给该用户主动发消息。

## 发送文本

回复消息：

```rust
let client_id = client
    .send_text(&msg.from_user_id, "你好", &msg.context_token)
    .await?;
```

主动推送：

```rust
let client_id = client.push(user_id, "这是一条主动通知").await?;
```

如果用户没有缓存过 `context_token`，`push` 会返回 `IlinkError::NoContextToken`。

## 发送媒体

自动识别文件类型、上传并发送：

```rust
let data = tokio::fs::read("photo.jpg").await?;

client
    .send_media_file(
        &msg.from_user_id,
        &msg.context_token,
        &data,
        "photo.jpg",
        Some("看看这张图"),
    )
    .await?;
```

分步上传和发送：

```rust
use openilink_sdk_rust::UploadMediaType;

let uploaded = client
    .upload_file(&data, &msg.from_user_id, UploadMediaType::Image)
    .await?;

client
    .send_image(&msg.from_user_id, &msg.context_token, &uploaded)
    .await?;
```

视频和文件：

```rust
client.send_video(user_id, context_token, &uploaded).await?;
client
    .send_file_attachment(user_id, context_token, "report.pdf", &uploaded)
    .await?;
```

## 下载媒体

```rust
use openilink_sdk_rust::MessageItemType;

for item in &msg.item_list {
    match item.item_type {
        MessageItemType::Image => {
            if let Some(media) = item.image_item.as_ref().and_then(|v| v.media.as_ref()) {
                let data = client.download_media(media).await?;
                println!("downloaded image: {} bytes", data.len());
            }
        }
        MessageItemType::Voice => {
            if let Some(voice) = item.voice_item.as_ref() {
                let wav = client.download_voice(voice).await?;
                println!("downloaded voice wav: {} bytes", wav.len());
            }
        }
        _ => {}
    }
}
```

`download_voice` 需要先通过 `ClientBuilder::silk_decoder` 配置解码器。只需要 WAV 封装时也可以直接调用：

```rust
let wav = openilink_sdk_rust::build_wav(&pcm, 24_000, 1, 16);
```

## 输入状态和配置

```rust
use openilink_sdk_rust::TypingStatus;

let config = client.get_config(user_id, context_token).await?;

client
    .send_typing(user_id, &config.typing_ticket, TypingStatus::Typing)
    .await?;

client
    .send_typing(user_id, &config.typing_ticket, TypingStatus::CancelTyping)
    .await?;
```

## 错误处理

```rust
use openilink_sdk_rust::IlinkError;

match err {
    IlinkError::Api { ret, errcode, errmsg } => {
        eprintln!("api error: ret={ret} errcode={errcode} errmsg={errmsg}");
    }
    IlinkError::Http { status, body } => {
        eprintln!("http error: status={status} body={body}");
    }
    IlinkError::NoContextToken => {
        eprintln!("该用户没有缓存 context_token，无法主动 push");
    }
    IlinkError::Cancelled => {
        eprintln!("monitor cancelled");
    }
    other => {
        eprintln!("other error: {other}");
    }
}
```

登录态过期可用 `is_session_expired` 判断：

```rust
if err.is_session_expired() {
    eprintln!("需要重新登录");
}
```

## 常用类型

```rust
UploadMediaType::Image;
UploadMediaType::Video;
UploadMediaType::File;
UploadMediaType::Voice;

MessageType::User;
MessageType::Bot;

MessageItemType::Text;
MessageItemType::Image;
MessageItemType::Voice;
MessageItemType::File;
MessageItemType::Video;

MessageState::New;
MessageState::Generating;
MessageState::Finish;
```

## 开发

常用检查命令：

```bash
cargo fmt
cargo check --example echo_bot
cargo test
```

当前测试覆盖：

- CDN AES 加解密、key 解析、URL 构造
- MIME 判断和扩展名映射
- 文本提取、引用消息处理
- WAV 封装
- HTTP 请求头、请求体和非 2xx 错误处理

## 项目结构

```text
src/
  auth.rs      # 扫码登录
  cdn.rs       # CDN 上传、下载、AES 加解密
  client.rs    # Client、Builder、基础 API
  error.rs     # IlinkError
  helpers.rs   # 工具函数
  media.rs     # 媒体发送
  mime.rs      # MIME 判断
  monitor.rs   # 长轮询监听
  types.rs     # 协议类型
  voice.rs     # SILK 解码扩展点和 WAV 封装
examples/
  echo_bot.rs  # 文本 echo bot 示例
tests/
  client_http.rs
```

## 状态

核心 SDK 能力已实现并可通过测试。后续建议继续补充更完整的端到端测试，尤其是 QR 登录完整流程、Monitor 退避/恢复、CDN 上传重试和媒体消息真实链路。

## 许可证

MIT
