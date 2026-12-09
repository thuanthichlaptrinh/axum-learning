use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};

use crate::{
    error::{AppError, AppResult},
    extract::{AppJson, AppPath, AppQuery},
    models::{CreateTodo, ListQuery, Page, Todo, UpdateTodo, validate_title},
    state::AppState,
};

const DEFAULT_LIMIT: usize = 10;
const MAX_LIMIT: usize = 100;

/// Được gắn vào /todos trong lib.rs
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(get_one).patch(update).delete(remove))
}

/// GET /todos?completed=true&page=1&limit=10
async fn list(
    State(state): State<AppState>,
    AppQuery(query): AppQuery<ListQuery>,
) -> Json<Page<Todo>> {
    let page = query.page.unwrap_or(1).max(1);
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);

    let todos = state.todos();
    let filtered: Vec<&Todo> = todos
        .values()
        .filter(|t| query.completed.is_none_or(|c| t.completed == c))
        .collect();

    let total = filtered.len();
    let items = filtered
        .into_iter()
        .skip((page - 1).saturating_mul(limit))
        .take(limit)
        .cloned()
        .collect();

    Json(Page {
        items,
        page,
        limit,
        total,
    })
}

/// POST /todos  { "title": "..." }  → 201 + header Location
async fn create(
    State(state): State<AppState>,
    AppJson(input): AppJson<CreateTodo>,
) -> AppResult<impl IntoResponse> {
    let title = validate_title(&input.title)?;

    let todo = Todo {
        id: state.next_id(),
        title,
        completed: false,
    };
    state.todos_mut().insert(todo.id, todo.clone());

    let location = format!("/todos/{}", todo.id);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(todo),
    ))
}

/// GET /todos/{id}
async fn get_one(
    State(state): State<AppState>,
    AppPath(id): AppPath<u64>,
) -> AppResult<Json<Todo>> {
    state
        .todos()
        .get(&id)
        .cloned()
        .map(Json)
        .ok_or(AppError::TodoNotFound(id))
}

/// PATCH /todos/{id}  { "title"?: "...", "completed"?: true }
async fn update(
    State(state): State<AppState>,
    AppPath(id): AppPath<u64>,
    AppJson(input): AppJson<UpdateTodo>,
) -> AppResult<Json<Todo>> {
    // Validate trước khi lấy khoá, để giữ khoá ngắn nhất có thể
    let title = input.title.as_deref().map(validate_title).transpose()?;

    let mut todos = state.todos_mut();
    let todo = todos.get_mut(&id).ok_or(AppError::TodoNotFound(id))?;

    if let Some(title) = title {
        todo.title = title;
    }
    if let Some(completed) = input.completed {
        todo.completed = completed;
    }

    Ok(Json(todo.clone()))
}

/// DELETE /todos/{id}  → 204
async fn remove(State(state): State<AppState>, AppPath(id): AppPath<u64>) -> AppResult<StatusCode> {
    state
        .todos_mut()
        .remove(&id)
        .map(|_| StatusCode::NO_CONTENT)
        .ok_or(AppError::TodoNotFound(id))
}
