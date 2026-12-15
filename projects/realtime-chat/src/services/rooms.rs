use crate::{
    AppState,
    auth::UserRef,
    error::{AppError, AppResult},
    realtime::{ServerEvent, Topic},
    repositories::{
        rooms::{self, Room},
        users,
    },
};

pub async fn create(state: &AppState, name: &str, user: &UserRef) -> AppResult<Room> {
    rooms::create(&state.db, name.trim(), user.id)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
                AppError::Conflict("Tên phòng đã tồn tại")
            }
            _ => e.into(),
        })
}

pub async fn join(state: &AppState, room_id: i64, user: &UserRef) -> AppResult<()> {
    if !rooms::exists(&state.db, room_id).await? {
        return Err(AppError::NotFound("phòng"));
    }
    Ok(rooms::join(&state.db, room_id, user.id).await?)
}

pub async fn leave(state: &AppState, room_id: i64, user: &UserRef) -> AppResult<()> {
    if !rooms::leave(&state.db, room_id, user.id).await? {
        return Err(AppError::NotAMember);
    }
    // Mọi instance nhận được sẽ đóng các socket của người này trong phòng
    let event = ServerEvent::Left { user: user.clone() };
    state.realtime.publish(Topic::Room(room_id), event).await;
    Ok(())
}

pub async fn ensure_member(state: &AppState, room_id: i64, user: &UserRef) -> AppResult<()> {
    if rooms::is_member(&state.db, room_id, user.id).await? {
        Ok(())
    } else if rooms::exists(&state.db, room_id).await? {
        Err(AppError::NotAMember)
    } else {
        Err(AppError::NotFound("phòng"))
    }
}

pub async fn online(state: &AppState, room_id: i64, user: &UserRef) -> AppResult<Vec<UserRef>> {
    ensure_member(state, room_id, user).await?;
    let ids: Vec<i64> = state
        .realtime
        .online_user_ids(room_id)
        .await?
        .into_iter()
        .collect();
    Ok(users::find_many(&state.db, &ids).await?)
}
