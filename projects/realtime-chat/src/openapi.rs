//! Tài liệu REST tại /docs. OpenAPI không mô tả được WebSocket, phần đó nằm trong README.

use utoipa::{
    Modify, OpenApi,
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
};

use crate::routes::{auth, live, rooms};

#[derive(OpenApi)]
#[openapi(
    info(title = "Realtime Chat", description = "Project 3 của lộ trình học Axum"),
    paths(
        auth::register, auth::login, auth::issue_ticket,
        rooms::list, rooms::create, rooms::join, rooms::leave,
        rooms::history, rooms::online, rooms::upload_image,
        live::notifications,
    ),
    modifiers(&BearerAuth),
)]
pub struct ApiDoc;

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
