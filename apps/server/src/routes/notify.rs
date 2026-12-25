//! Small notification helpers used by message/DM/friend routes.

use serde_json::json;
use uuid::Uuid;

use crate::state::{AppState, GatewayEvent};

/// Scans message content for `@username` mentions of guild members and creates
/// "mention" notifications for matched users (excluding the author).
pub async fn notify_mentions(
    state: &AppState,
    guild_id: Uuid,
    channel_id: Uuid,
    content: &str,
    message_id: Uuid,
    author_id: Uuid,
) {
    let member_ids = match state.repo.list_guild_member_ids(guild_id).await {
        Ok(ids) => ids,
        Err(_) => return,
    };
    for uid in member_ids {
        if uid == author_id {
            continue;
        }
        let user = match state.repo.find_user(uid).await {
            Ok(Some(u)) => u,
            _ => continue,
        };
        let needle = format!("@{}", user.username);
        if !content.contains(&needle) {
            continue;
        }
        let payload = json!({
            "guild_id": guild_id,
            "channel_id": channel_id,
            "message_id": message_id,
            "by_user_id": author_id,
        });
        if let Ok(n) = state
            .repo
            .create_notification(uid, "mention", payload)
            .await
        {
            let _ = state.events.send(GatewayEvent::Notification(n));
        }
    }
}

/// Creates a "dm" notification for each DM member except the author.
pub async fn notify_dm(
    state: &AppState,
    dm_id: Uuid,
    message_id: Uuid,
    author_id: Uuid,
    member_ids: &[Uuid],
) {
    for uid in member_ids {
        if *uid == author_id {
            continue;
        }
        let payload = json!({
            "dm_channel_id": dm_id,
            "message_id": message_id,
            "by_user_id": author_id,
        });
        if let Ok(n) = state.repo.create_notification(*uid, "dm", payload).await {
            let _ = state.events.send(GatewayEvent::Notification(n));
        }
    }
}

/// Creates a "friend_request" notification for the target user.
pub async fn notify_friend_request(state: &AppState, target_user_id: Uuid, from_user_id: Uuid) {
    let payload = json!({ "from_user_id": from_user_id });
    if let Ok(n) = state
        .repo
        .create_notification(target_user_id, "friend_request", payload)
        .await
    {
        let _ = state.events.send(GatewayEvent::Notification(n));
    }
}
