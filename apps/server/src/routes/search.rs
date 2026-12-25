//! Message search endpoint.

use axum::{extract::{Query, State}, Json};
use sicard_core::{validate_search_query, SearchHit, SearchQuery};

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Searches messages in channels and DMs visible to the authenticated user.
pub async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<SearchHit>>, ApiError> {
    let q = validate_search_query(&query.q)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let hits = state
        .repo
        .search_messages(user_id, &q, limit, query.channel_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(hits))
}
