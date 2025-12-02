use actix_web::{get, http::{header::ContentType, StatusCode}, HttpResponse};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

fn counter() -> &'static AtomicUsize {
    static COUNTER: OnceLock<AtomicUsize> = OnceLock::new();
    COUNTER.get_or_init(|| AtomicUsize::new(1))
}

pub fn visit() -> usize {
    counter().fetch_add(1, Ordering::Relaxed)
}

#[get("/count")]
pub async fn count() -> actix_web::Result<HttpResponse> {
    let curr_count = visit();

    Ok(HttpResponse::build(StatusCode::OK)
        .content_type(ContentType::plaintext())
        .body(format!("Visit count: {}", curr_count)))
}