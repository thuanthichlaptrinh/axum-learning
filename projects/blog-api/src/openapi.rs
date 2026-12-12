//! Tài liệu OpenAPI, xem tại http://localhost:3000/docs
//! Thêm handler mới thì nhớ thêm vào `paths(...)` bên dưới.

use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};

use crate::routes::{auth, comments, health, posts, users};

#[derive(OpenApi)]
#[openapi(
    info(title = "Blog API", description = "Project 2 của lộ trình học Axum"),
    paths(
        health::health, health::ready,
        auth::register, auth::login,
        users::me, users::update_me, users::get_one,
        posts::list, posts::create, posts::get_one, posts::update, posts::remove,
        comments::list, comments::create, comments::remove,
    ),
    modifiers(&BearerAuth),
)]
pub struct ApiDoc;

/// Thêm nút "Authorize" vào Swagger UI để dán token
struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi
            .components
            .get_or_insert_default()
            .add_security_scheme(
                "bearer",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
    }
}
