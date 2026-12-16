use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use homns::Client;
use homns_server::{AppState, Config, router};
use http_body_util::BodyExt;
use std::path::Path;
use std::sync::Arc;
use tower::ServiceExt;

fn app() -> Router {
    let config = Config {
        bind: "127.0.0.1:0".into(),
        static_dir: "static".into(),
        records_dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/records"),
        rows: 256,
        cols_per_record: 16,
    };
    router(
        Arc::new(AppState::load(&config).unwrap()),
        Path::new("static"),
    )
}

fn get(path: &str) -> Request<Body> {
    Request::builder().uri(path).body(Body::empty()).unwrap()
}

fn post(path: &str, body: Vec<u8>) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri(path)
        .body(Body::from(body))
        .unwrap()
}

async fn send(app: Router, request: Request<Body>) -> (StatusCode, HeaderMap, Bytes) {
    let response = app.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    (
        parts.status,
        parts.headers,
        body.collect().await.unwrap().to_bytes(),
    )
}

async fn digest_of(app: &Router) -> String {
    let (_, _, body) = send(app.clone(), get("/pir/meta")).await;
    let meta: serde_json::Value = serde_json::from_slice(&body).unwrap();
    meta["digest"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn full_retrieval_over_http() {
    let app = app();
    let (_, _, body) = send(app.clone(), get("/pir/meta")).await;
    let meta: homns::Meta = serde_json::from_slice(&body).unwrap();
    let (status, headers, hint) =
        send(app.clone(), get(&format!("/pir/hint/{}", meta.digest))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers["cache-control"],
        "public, max-age=31536000, immutable"
    );
    let client = Client::new(meta.params().unwrap(), meta.a_seed_bytes().unwrap(), &hint).unwrap();
    let query = client.query(1, [5; 32]).unwrap();
    let (status, headers, answer) =
        send(app, post(&format!("/pir/query/{}", meta.digest), query)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["cache-control"], "no-store");
    assert_eq!(
        client.recover([5; 32], &answer).unwrap(),
        b"bravo <script>alert(1)</script>\n"
    );
}

#[tokio::test]
async fn stale_digest_is_a_conflict() {
    let (status, _, _) = send(
        app(),
        post(&format!("/pir/query/{}", "0".repeat(64)), vec![0; 3072]),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn wrong_body_length_is_rejected() {
    let app = app();
    let digest = digest_of(&app).await;
    let (short, _, _) = send(
        app.clone(),
        post(&format!("/pir/query/{digest}"), vec![0; 3071]),
    )
    .await;
    assert_eq!(short, StatusCode::BAD_REQUEST);
    let (long, _, _) = send(app, post(&format!("/pir/query/{digest}"), vec![0; 3073])).await;
    assert_eq!(long, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn unknown_hint_digest_is_not_found() {
    let (status, _, _) = send(app(), get(&format!("/pir/hint/{}", "0".repeat(64)))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn query_endpoint_rejects_get() {
    let app = app();
    let digest = digest_of(&app).await;
    let (status, _, _) = send(app, get(&format!("/pir/query/{digest}"))).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn index_redirect_health_and_headers() {
    let app = app();
    let (status, headers, _) = send(app.clone(), get("/pir")).await;
    assert_eq!(status, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(headers["location"], "/pir/");
    let (status, headers, body) = send(app.clone(), get("/pir/")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(std::str::from_utf8(&body).unwrap().contains("id=\"app\""));
    assert!(
        headers["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("connect-src 'self'")
    );
    assert_eq!(headers["x-frame-options"], "DENY");
    let (_, _, body) = send(app.clone(), get("/pir/healthz")).await;
    assert_eq!(&body[..], b"ok");
    let (status, _, _) = send(app, get("/elsewhere")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn stale_digest_wins_over_body_length() {
    let (status, _, _) = send(
        app(),
        post(&format!("/pir/query/{}", "0".repeat(64)), vec![0; 3073]),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn static_assets_are_never_served_stale() {
    let config = Config {
        bind: "127.0.0.1:0".into(),
        static_dir: "static".into(),
        records_dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/records"),
        rows: 256,
        cols_per_record: 16,
    };
    let static_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../static");
    let app = router(Arc::new(AppState::load(&config).unwrap()), &static_dir);
    let (status, headers, body) = send(app.clone(), get("/pir/static/style.css")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!body.is_empty());
    assert_eq!(headers["cache-control"], "no-cache");
    assert!(!headers.contains_key("last-modified"));
    let conditional = Request::builder()
        .uri("/pir/static/style.css")
        .header("if-modified-since", "Fri, 01 Jan 2100 00:00:00 GMT")
        .body(Body::empty())
        .unwrap();
    let (status, headers, _) = send(app, conditional).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["cache-control"], "no-cache");
}
