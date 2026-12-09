use std::{
    collections::BTreeMap,
    sync::{
        Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicU64, Ordering},
    },
};

use crate::models::Todo;

/// State dùng chung. Clone chỉ tăng bộ đếm của Arc.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Store>,
}

struct Store {
    // BTreeMap giữ thứ tự theo id, nên danh sách và phân trang ổn định
    todos: RwLock<BTreeMap<u64, Todo>>,
    next_id: AtomicU64,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Store {
                todos: RwLock::new(BTreeMap::new()),
                next_id: AtomicU64::new(1),
            }),
        }
    }

    pub fn next_id(&self) -> u64 {
        self.inner.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Khoá đọc. Nếu lock bị "poison" (một thread panic khi đang giữ khoá)
    /// thì vẫn lấy dữ liệu bên trong thay vì panic theo.
    pub fn todos(&self) -> RwLockReadGuard<'_, BTreeMap<u64, Todo>> {
        self.inner
            .todos
            .read()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Khoá ghi
    pub fn todos_mut(&self) -> RwLockWriteGuard<'_, BTreeMap<u64, Todo>> {
        self.inner
            .todos
            .write()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
