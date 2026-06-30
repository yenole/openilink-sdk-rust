use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use openilink_sdk_rust::{Client, GetUpdatesResp, MessageState, MessageType};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Mutex;

#[derive(Default)]
struct AppState {
    last_headers: Mutex<Option<HeaderMap>>,
    last_body: Mutex<Option<Value>>,
}

async fn spawn_app(status: StatusCode) -> (String, Arc<AppState>) {
    let state = Arc::new(AppState::default());
    let app = Router::new()
        .route("/ilink/bot/getupdates", post(get_updates))
        .route("/ilink/bot/sendmessage", post(send_message))
        .with_state((state.clone(), status));
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (format!("http://{addr}"), state)
}

async fn get_updates(
    State((state, status)): State<(Arc<AppState>, StatusCode)>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    *state.last_headers.lock().await = Some(headers);
    *state.last_body.lock().await = Some(body);
    if status != StatusCode::OK {
        return (status, "moved").into_response();
    }
    Json(GetUpdatesResp {
        ret: 0,
        get_updates_buf: "cursor-1".into(),
        longpolling_timeout_ms: 40_000,
        ..Default::default()
    })
    .into_response()
}

async fn send_message(
    State((state, _status)): State<(Arc<AppState>, StatusCode)>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    *state.last_headers.lock().await = Some(headers);
    *state.last_body.lock().await = Some(body);
    Json(json!({})).into_response()
}

#[tokio::test]
async fn get_updates_posts_headers_and_body() {
    let (base_url, state) = spawn_app(StatusCode::OK).await;
    let client = Client::builder()
        .token("  my-token  ")
        .base_url(base_url)
        .route_tag("route-x")
        .build();

    let resp = client.get_updates("buf-1", None).await.unwrap();
    assert_eq!(resp.get_updates_buf, "cursor-1");
    assert_eq!(resp.longpolling_timeout_ms, 40_000);

    let headers = state.last_headers.lock().await.clone().unwrap();
    assert_eq!(headers.get("iLink-App-Id").unwrap(), "bot");
    assert_eq!(headers.get("iLink-App-ClientVersion").unwrap(), "131334");
    assert_eq!(headers.get("AuthorizationType").unwrap(), "ilink_bot_token");
    assert_eq!(headers.get("Authorization").unwrap(), "Bearer my-token");
    assert_eq!(headers.get("SKRouteTag").unwrap(), "route-x");
    assert!(headers.get("X-WECHAT-UIN").is_some());

    let body = state.last_body.lock().await.clone().unwrap();
    assert_eq!(body["get_updates_buf"], "buf-1");
    assert_eq!(body["base_info"]["channel_version"], "2.1.6");
}

#[tokio::test]
async fn non_2xx_is_http_error() {
    let (base_url, _state) = spawn_app(StatusCode::MOVED_PERMANENTLY).await;
    let client = Client::builder().token("tok").base_url(base_url).build();
    let err = client.get_updates("", None).await.unwrap_err();
    assert!(err.to_string().contains("http 301"));
}

#[tokio::test]
async fn send_text_includes_from_user_id_and_base_info() {
    let (base_url, state) = spawn_app(StatusCode::OK).await;
    let client = Client::builder().token("tok").base_url(base_url).build();
    let id = client
        .send_text("user-1", "hello", "ctx-tok")
        .await
        .unwrap();
    assert!(id.starts_with("openclaw-weixin:"));

    let body = state.last_body.lock().await.clone().unwrap();
    assert!(
        body["msg"]
            .as_object()
            .unwrap()
            .contains_key("from_user_id")
    );
    assert_eq!(body["msg"]["to_user_id"], "user-1");
    assert_eq!(body["msg"]["context_token"], "ctx-tok");
    assert_eq!(body["msg"]["message_type"], MessageType::Bot as i32);
    assert_eq!(body["msg"]["message_state"], MessageState::Finish as i32);
    assert_eq!(body["msg"]["item_list"][0]["text_item"]["text"], "hello");
    assert_eq!(body["base_info"]["channel_version"], "2.1.6");
}
