use std::path::Path as FsPath;
use std::sync::Arc;
use std::time::Duration;

use std::error::Error as StdError;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderName, HeaderValue, Request, StatusCode, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use http_body_util::LengthLimitError;
use tower::ServiceExt;
use tower::limit::GlobalConcurrencyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::timeout::TimeoutLayer;

use crate::AppState;
use crate::headers;

static SECURITY_HEADERS: [(HeaderName, HeaderValue); 8] = [
    (
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; \
frame-ancestors 'none'",
        ),
    ),
    (
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    ),
    (header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")),
    (
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    ),
    (
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=63072000; includeSubDomains"),
    ),
    (
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static(
            "camera=(), geolocation=(), microphone=(), payment=(), usb=(), \
browsing-topics=()",
        ),
    ),
    (
        HeaderName::from_static("cross-origin-opener-policy"),
        HeaderValue::from_static("same-origin"),
    ),
    (
        HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    ),
];

const INDEX_HTML: &str = include_str!("../assets/index.html");
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_CONCURRENT_REQUESTS: usize = 64;
const NO_CACHE: &str = "no-cache";
const NO_STORE: &str = "no-store";
const IMMUTABLE: &str = "public, max-age=31536000, immutable";

pub fn router(state: Arc<AppState>, static_dir: &FsPath) -> Router {
    let query_len = state.db.params().query_len_bytes();
    Router::new()
        .route("/pir", get(|| async { Redirect::permanent("/pir/") }))
        .route("/pir/", get(|| async { Html(INDEX_HTML) }))
        .route("/pir/healthz", get(|| async { "ok" }))
        .route("/pir/meta", get(meta))
        .route("/pir/hint/{digest}", get(hint))
        .route("/pir/query/{digest}", post(query))
        .nest_service("/pir/static", static_service(static_dir))
        .with_state(state)
        .layer(DefaultBodyLimit::max(query_len))
        .layer(GlobalConcurrencyLimitLayer::new(MAX_CONCURRENT_REQUESTS))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(headers::set_all(&SECURITY_HEADERS))
}

fn static_service(
    static_dir: &FsPath,
) -> impl tower::Service<
    Request<Body>,
    Response = Response,
    Error = std::convert::Infallible,
    Future: Send,
> + Clone
+ use<> {
    ServeDir::new(static_dir)
        .map_request(|mut request: Request<Body>| {
            request.headers_mut().remove(header::IF_MODIFIED_SINCE);
            request.headers_mut().remove(header::IF_UNMODIFIED_SINCE);
            request
        })
        .map_response(|response| {
            let mut response = response.map(Body::new);
            let headers = response.headers_mut();
            headers.remove(header::LAST_MODIFIED);
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_CACHE));
            response
        })
}

async fn meta(State(state): State<Arc<AppState>>) -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, NO_CACHE),
        ],
        state.meta_json.clone(),
    )
        .into_response()
}

async fn hint(State(state): State<Arc<AppState>>, Path(digest): Path<String>) -> Response {
    if digest != state.digest {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        [
            (header::CONTENT_TYPE, "application/octet-stream"),
            (header::CACHE_CONTROL, IMMUTABLE),
        ],
        state.hint.clone(),
    )
        .into_response()
}

async fn query(
    State(state): State<Arc<AppState>>,
    Path(digest): Path<String>,
    body: Body,
) -> Response {
    if digest != state.digest {
        return StatusCode::CONFLICT.into_response();
    }
    let expected = state.db.params().query_len_bytes();
    let bytes: Bytes = match axum::body::to_bytes(body, expected).await {
        Ok(bytes) => bytes,
        Err(error) if is_length_limit(&error) => {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        }
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    if bytes.len() != expected {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let answered = tokio::task::spawn_blocking(move || state.db.answer(&bytes)).await;
    match answered {
        Ok(Ok(answer)) => (
            [
                (header::CONTENT_TYPE, "application/octet-stream"),
                (header::CACHE_CONTROL, NO_STORE),
            ],
            answer,
        )
            .into_response(),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn is_length_limit(error: &(dyn StdError + 'static)) -> bool {
    let mut source: Option<&(dyn StdError + 'static)> = Some(error);
    while let Some(current) = source {
        if current.is::<LengthLimitError>() {
            return true;
        }
        source = current.source();
    }
    false
}
