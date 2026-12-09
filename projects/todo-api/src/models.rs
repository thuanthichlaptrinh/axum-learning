use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub const MAX_TITLE_LEN: usize = 200;

#[derive(Debug, Clone, Serialize)]
pub struct Todo {
    pub id: u64,
    pub title: String,
    pub completed: bool,
}

/// Body của POST /todos
#[derive(Debug, Deserialize)]
pub struct CreateTodo {
    pub title: String,
}

/// Body của PATCH /todos/{id}: field nào có thì mới cập nhật
#[derive(Debug, Deserialize)]
pub struct UpdateTodo {
    pub title: Option<String>,
    pub completed: Option<bool>,
}

/// Query của GET /todos?completed=true&page=1&limit=10
#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub completed: Option<bool>,
    pub page: Option<usize>,
    pub limit: Option<usize>,
}

/// Kết quả có phân trang
#[derive(Debug, Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: usize,
    pub limit: usize,
    pub total: usize,
}

/// Cắt khoảng trắng hai đầu và kiểm tra độ dài title
pub fn validate_title(title: &str) -> Result<String, AppError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::Validation("title không được để trống".into()));
    }
    if title.chars().count() > MAX_TITLE_LEN {
        return Err(AppError::Validation(format!(
            "title tối đa {MAX_TITLE_LEN} ký tự"
        )));
    }
    Ok(title.to_string())
}
