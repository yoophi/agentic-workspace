use std::sync::Arc;

use axum::{
    body::Body,
    extract::Path,
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
};

pub async fn index() -> Response {
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; form-action 'none'; base-uri 'none'"),
        ],
        Html(include_str!("swagger/index.html")),
    )
        .into_response()
}

pub async fn asset(Path(name): Path<String>) -> Response {
    match name.as_str() {
        "viewer.js" => (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!("swagger/viewer.js"),
        )
            .into_response(),
        "swagger-ui.css" | "swagger-ui-bundle.js" => {
            match utoipa_swagger_ui::serve(&name, Arc::default()) {
                Ok(Some(file)) => (
                    [(header::CONTENT_TYPE, file.content_type)],
                    Body::from(file.bytes),
                )
                    .into_response(),
                _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            }
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
