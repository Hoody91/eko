use axum::{
    Router,
    extract::{ConnectInfo, DefaultBodyLimit, Json, Query, rejection::JsonRejection},
    http::{HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, net::SocketAddr};
use tracing::{info, warn};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Serialize)]
struct EchoResponse {
    method: String,
    uri: String,
    headers: BTreeMap<String, String>,
    query: BTreeMap<String, String>,
    remote_addr: String,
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
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let app = build_app();

    let default_addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    let addr = std::env::var("EKO_ADDR").map_or_else(
        |_| default_addr,
        |value| {
            value.parse().unwrap_or_else(|_| {
                warn!("invalid EKO_ADDR '{value}', using default");
                default_addr
            })
        },
    );

    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!("listening on http://{addr}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}

fn build_app() -> Router {
    Router::new()
        .route("/", post(echo_handler).put(echo_handler))
        .route("/{*path}", post(echo_handler).put(echo_handler))
        .layer(DefaultBodyLimit::max(1024 * 1024))
}

async fn echo_handler(
    ConnectInfo(remote_addr): ConnectInfo<SocketAddr>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    Query(query): Query<BTreeMap<String, String>>,
    payload: Result<Json<Value>, JsonRejection>,
) -> Response {
    info!(
        %method,
        %uri,
        %remote_addr,
        header_count = headers.len(),
        query_count = query.len(),
        "echo request"
    );
    match payload {
        Ok(Json(body)) => {
            let response = EchoResponse {
                method: method.to_string(),
                uri: uri.to_string(),
                headers: headers_to_map(&headers),
                query,
                remote_addr: remote_addr.to_string(),
                body,
            };
            Json(response).into_response()
        }
        Err(rejection) => {
            warn!(
                %method,
                %uri,
                %remote_addr,
                error = %rejection.body_text(),
                "invalid json body"
            );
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
        map.entry(name.to_string())
            .and_modify(|v| {
                v.push_str(", ");
                v.push_str(&value_str);
            })
            .or_insert(value_str);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use serde_json::Value;
    use tower::ServiceExt;

    fn with_connect_info(mut request: Request<Body>) -> Request<Body> {
        let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
        request.extensions_mut().insert(ConnectInfo(addr));
        request
    }

    async fn response_json(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("read response body");
        serde_json::from_slice(&bytes).expect("parse json")
    }

    #[tokio::test]
    async fn echoes_body_and_metadata() {
        let app = build_app();
        let request = Request::builder()
            .method("POST")
            .uri("/ping?hello=world")
            .header("content-type", "application/json")
            .header("x-test", "alpha")
            .body(Body::from(r#"{"ok":true}"#))
            .expect("build request");
        let response = app.oneshot(with_connect_info(request)).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let json = response_json(response).await;
        assert_eq!(json["method"], "POST");
        assert_eq!(json["uri"], "/ping?hello=world");
        assert_eq!(json["query"]["hello"], "world");
        assert_eq!(json["remote_addr"], "127.0.0.1:8080");
        assert_eq!(json["headers"]["x-test"], "alpha");
        assert_eq!(json["body"]["ok"], true);
    }

    #[tokio::test]
    async fn rejects_invalid_json() {
        let app = build_app();
        let request = Request::builder()
            .method("PUT")
            .uri("/bad")
            .header("content-type", "application/json")
            .body(Body::from("not json"))
            .expect("build request");
        let response = app.oneshot(with_connect_info(request)).await.unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);

        let json = response_json(response).await;
        assert!(json.get("error").is_some());
    }

    #[tokio::test]
    async fn merges_duplicate_headers() {
        let app = build_app();
        let request = Request::builder()
            .method("POST")
            .uri("/dup")
            .header("content-type", "application/json")
            .header("x-dup", "a")
            .header("x-dup", "b")
            .body(Body::from(r#"{"ok":true}"#))
            .expect("build request");
        let response = app.oneshot(with_connect_info(request)).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let json = response_json(response).await;
        assert_eq!(json["headers"]["x-dup"], "a, b");
    }
}
