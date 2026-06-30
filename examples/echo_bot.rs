use openilink_sdk_rust::{Client, IlinkError, LoginCallbacks, MonitorOptions, extract_text};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> openilink_sdk_rust::Result<()> {
    let client = Client::new("");

    println!("Fetching QR code...");
    let login = client
        .login_with_qr(Some(LoginCallbacks {
            on_qrcode: Some(Arc::new(|img| {
                println!("\nScan QR code with WeChat:\n{img}\n");
            })),
            on_scanned: Some(Arc::new(|| {
                println!("Scanned, confirm on WeChat...");
            })),
            on_expired: Some(Arc::new(|attempt, max| {
                println!("QR expired, refreshing ({attempt}/{max})...");
            })),
        }))
        .await?;

    if !login.connected {
        eprintln!("Login incomplete: {}", login.message);
        return Ok(());
    }
    println!(
        "Connected! BotID={} UserID={}\n",
        login.bot_id, login.user_id
    );

    let cancel = CancellationToken::new();
    let signal_cancel = cancel.clone();
    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        signal_cancel.cancel();
    });

    println!("Listening for messages... (Ctrl+C to quit)");
    let result = client
        .monitor(
            cancel,
            |msg| {
                let client = client.clone();
                async move {
                    let from = msg.from_user_id.clone();
                    let token = msg.context_token.clone();
                    let text = extract_text(&msg);
                    if text.is_empty() {
                        return;
                    }

                    println!("[{from}] {text}");
                    if let Err(err) = client
                        .send_text(&from, &format!("echo: {text}"), &token)
                        .await
                    {
                        eprintln!("Reply failed: {err}");
                    }
                }
            },
            MonitorOptions {
                initial_buf: load_buf(),
                on_buf_update: Some(Arc::new(|buf| {
                    if let Err(err) = fs::write(buf_path(), buf) {
                        eprintln!("Save update buffer failed: {err}");
                    }
                })),
                on_error: Some(Arc::new(|err| {
                    eprintln!("Monitor error: {err}");
                })),
                on_session_expired: Some(Arc::new(|| {
                    eprintln!("Session expired, will retry in 1h");
                })),
                ..Default::default()
            },
        )
        .await;

    match result {
        Err(IlinkError::Cancelled) => Ok(()),
        other => other,
    }
}

fn buf_path() -> PathBuf {
    std::env::temp_dir().join("openilink-echo-bot-sync.dat")
}

fn load_buf() -> String {
    fs::read_to_string(buf_path()).unwrap_or_default()
}
