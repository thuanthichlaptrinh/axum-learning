//! Bài 10: Testing. Xem docs/axum-docs/10-testing.md
//!
//! Test là phần chính của bài này, nằm ở tests/api.rs:
//!   cargo test -p lesson-10-testing
//!
//! Vì sao có lib.rs? Thư mục tests/ chỉ gọi được code trong lib, không gọi được main.rs.
//! Nên hàm dựng router `app()` đặt ở đây, main.rs chỉ việc mở cổng và chạy.

use std::sync::{Arc, RwLock};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};

/// Nguồn thời gian. Tách thành trait để test thay bằng đồng hồ giả:
/// nếu gọi thẳng giờ hệ thống thì test buổi sáng xanh, buổi tối đỏ.
pub trait Clock: Send + Sync {
    /// Giờ hiện tại, 0–23 (UTC)
    fn hour(&self) -> u8;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn hour(&self) -> u8 {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        (secs / 3600 % 24) as u8
    }
}

#[derive(Clone)]
pub struct AppState {
    pub clock: Arc<dyn Clock>,
    pub notes: Arc<RwLock<Vec<Note>>>,
}

impl AppState {
    pub fn new(clock: impl Clock + 'static) -> Self {
        Self {
            clock: Arc::new(clock),
            notes: Arc::default(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/greet/{name}", get(greet))
        .route("/notes", get(list_notes).post(add_note))
        .with_state(state)
}

/// Hàm thuần (không async, không HTTP) là thứ dễ test nhất. Cố tách logic ra dạng này.
pub fn greeting(hour: u8) -> &'static str {
    match hour {
        5..=11 => "Chào buổi sáng",
        12..=17 => "Chào buổi chiều",
        _ => "Chào buổi tối",
    }
}

async fn greet(State(state): State<AppState>, Path(name): Path<String>) -> String {
    format!("{}, {name}", greeting(state.clock.hour()))
}

async fn list_notes(State(state): State<AppState>) -> Json<Vec<Note>> {
    Json(state.notes.read().unwrap().clone())
}

async fn add_note(
    State(state): State<AppState>,
    Json(note): Json<Note>,
) -> Result<(StatusCode, Json<Note>), StatusCode> {
    if note.text.trim().is_empty() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    state.notes.write().unwrap().push(note.clone());
    Ok((StatusCode::CREATED, Json(note)))
}

// Unit test: nằm cùng file, test từng hàm nhỏ, chạy cực nhanh
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greeting_depends_on_hour() {
        assert_eq!(greeting(5), "Chào buổi sáng");
        assert_eq!(greeting(11), "Chào buổi sáng");
        assert_eq!(greeting(12), "Chào buổi chiều");
        assert_eq!(greeting(18), "Chào buổi tối");
        assert_eq!(greeting(0), "Chào buổi tối");
    }
}
