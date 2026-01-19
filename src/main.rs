use axum::{
    Router,
    extract::{Json, Path, rejection::JsonRejection},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, net::SocketAddr};
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Serialize)]
struct EchoResponse {
    method: String,
    uri: String,
    headers: BTreeMap<String, String>,
    body: Value,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

#[tokio::main]
async fn main() -> Result<(), std::io::Error> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let app = Router::new().route("/{*path}", post(echo_handler).put(echo_handler));

    let addr = std::env::var("EKO_ADDR")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 3000)));

    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!("listening on http://{addr}");
    axum::serve(listener, app).await
}

async fn echo_handler(
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    _path: Path<String>,
    payload: Result<Json<Value>, JsonRejection>,
) -> Response {
    match payload {
        Ok(Json(body)) => {
            let response = EchoResponse {
                method: method.to_string(),
                uri: uri.to_string(),
                headers: headers_to_map(&headers),
                body,
            };
            Json(response).into_response()
        }
        Err(rejection) => {
            let error = ErrorResponse {
                error: rejection.body_text(),
            };
            (StatusCode::BAD_REQUEST, Json(error)).into_response()
        }
    }
}

fn headers_to_map(headers: &HeaderMap) -> BTreeMap<String, String> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (name, value) in headers {
        let value_str = String::from_utf8_lossy(value.as_bytes()).to_string();
        match map.get_mut(name.as_str()) {
            Some(existing) => {
                existing.push_str(", ");
                existing.push_str(&value_str);
            }
            None => {
                map.insert(name.to_string(), value_str);
            }
        }
    }
    map
}
