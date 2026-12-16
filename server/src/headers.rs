use axum::http::{HeaderName, HeaderValue, Response};
use tower::util::MapResponseLayer;

pub type HeaderSet = &'static [(HeaderName, HeaderValue)];

pub fn set_all<B>(
    headers: HeaderSet,
) -> MapResponseLayer<impl Fn(Response<B>) -> Response<B> + Clone + Send + Sync + 'static> {
    MapResponseLayer::new(move |mut res: Response<B>| {
        let map = res.headers_mut();
        for (name, value) in headers {
            map.insert(name, value.clone());
        }
        res
    })
}
