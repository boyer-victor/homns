use gloo_net::http::{Request, Response};
use homns::Meta;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    Status(u16),
    Network(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::Status(code) => write!(f, "server answered {code}"),
            ApiError::Network(message) => write!(f, "network failure: {message}"),
        }
    }
}

fn transport(error: gloo_net::Error) -> ApiError {
    ApiError::Network(error.to_string())
}

async fn body_of(response: Response) -> Result<Vec<u8>, ApiError> {
    if !response.ok() {
        return Err(ApiError::Status(response.status()));
    }
    response.binary().await.map_err(transport)
}

pub async fn fetch_meta() -> Result<Meta, ApiError> {
    let response = Request::get("/pir/meta").send().await.map_err(transport)?;
    let bytes = body_of(response).await?;
    serde_json::from_slice(&bytes).map_err(|e| ApiError::Network(e.to_string()))
}

pub async fn fetch_hint(digest: &str) -> Result<Vec<u8>, ApiError> {
    let response = Request::get(&format!("/pir/hint/{digest}"))
        .send()
        .await
        .map_err(transport)?;
    body_of(response).await
}

pub async fn post_query(digest: &str, body: Vec<u8>) -> Result<Vec<u8>, ApiError> {
    let response = Request::post(&format!("/pir/query/{digest}"))
        .header("content-type", "application/octet-stream")
        .body(js_sys::Uint8Array::from(body.as_slice()))
        .map_err(transport)?
        .send()
        .await
        .map_err(transport)?;
    body_of(response).await
}
