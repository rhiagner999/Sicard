# Sicard API (Block 2)

Base: `/api/v1` (unless noted). Authenticated endpoints require `Authorization: Bearer <token>`.

## Health / Auth / Core

| Method | Path | Auth | Body | Notes |
|---|---|---|---|---|
| GET | `/health` | no | - | Returns backend status |
| POST | `/api/v1/auth/register` | no | `{username, display_name, password}` | Creates user + token |
| POST | `/api/v1/auth/login` | no | `{username, password}` | Returns token |
| GET | `/api/v1/users/@me` | yes | - | Current user |
| GET | `/api/v1/guilds` | yes | - | Guilds for current user |
| POST | `/api/v1/guilds` | yes | `{name}` | Creates guild |
| GET | `/api/v1/guilds/{guild_id}/channels` | yes | - | Requires membership + VIEW_CHANNEL |
| POST | `/api/v1/guilds/{guild_id}/channels` | yes | `{name, kind}` | Requires MANAGE_CHANNELS |
| GET | `/api/v1/channels/{channel_id}/messages?limit=&before=` | yes | - | Newest first; includes `attachments` and `reactions` (`count`, `me`) |
| POST | `/api/v1/channels/{channel_id}/messages` | yes | `{content, attachment_ids?}` | Broadcasts gateway `message`; creates mention notifications |
| POST | `/api/v1/channels/{channel_id}/attachments` | yes | multipart | Upload attachment |
| GET | `/api/v1/attachments/{id}` | yes | - | Download attachment |
| GET | `/api/v1/gateway` | no (upgrade) | - | WebSocket; emits `hello`, `message`, `reaction`, `dm`, `notification` |

## Friends

| Method | Path | Auth | Body | Notes |
|---|---|---|---|---|
| GET | `/api/v1/friends` | yes | - | List friends/requests (`status`: pending/accepted/blocked) |
| POST | `/api/v1/friends/requests` | yes | `{username}` | 201 Friend; 404 unknown user; 409 if exists |
| POST | `/api/v1/friends/requests/{username}/accept` | yes | - | Accept pending request; returns Friend |
| POST | `/api/v1/friends/requests/{username}/decline` | yes | - | 204; declines/removes pending request |
| DELETE | `/api/v1/friends/{username}` | yes | - | 204; removes friend/request |

## Direct Messages

| Method | Path | Auth | Body | Notes |
|---|---|---|---|---|
| GET | `/api/v1/dms` | yes | - | List DM channels for current user |
| POST | `/api/v1/dms` | yes | `{username}` | Opens or returns existing 2-person DM |
| GET | `/api/v1/dms/{dm_id}/messages?limit=&before=` | yes | - | Members only; includes reactions |
| POST | `/api/v1/dms/{dm_id}/messages` | yes | `{content, attachment_ids?}` | Members only; broadcasts gateway `dm`; creates `dm` notification |

## Reactions

| Method | Path | Auth | Body | Notes |
|---|---|---|---|---|
| PUT | `/api/v1/channels/{channel_id}/messages/{message_id}/reactions/{emoji}` | yes | - | 204; idempotent add; broadcasts gateway `reaction` |
| DELETE | `/api/v1/channels/{channel_id}/messages/{message_id}/reactions/{emoji}` | yes | - | 204; removes caller reaction; broadcasts gateway `reaction` |

## Threads

| Method | Path | Auth | Body | Notes |
|---|---|---|---|---|
| POST | `/api/v1/channels/{channel_id}/messages/{message_id}/threads` | yes | `{name}` | Creates thread for parent message |
| GET | `/api/v1/channels/{channel_id}/threads` | yes | - | Lists threads in channel |
| GET | `/api/v1/threads/{thread_id}/messages?limit=&before=` | yes | - | Lists thread messages (includes reactions) |
| POST | `/api/v1/threads/{thread_id}/messages` | yes | `{content}` | Posts thread message; broadcasts gateway `message` |

## Notifications / Read State / Search

| Method | Path | Auth | Body | Notes |
|---|---|---|---|---|
| GET | `/api/v1/notifications?limit=` | yes | - | Newest first |
| POST | `/api/v1/notifications/read` | yes | `{ids?: [uuid]}` | 204; marks all read when `ids` omitted |
| POST | `/api/v1/channels/{channel_id}/ack` | yes | `{message_id}` | 204; sets last read message |
| GET | `/api/v1/read-states` | yes | - | Returns `{channel_id, last_read_message_id}` entries |
| GET | `/api/v1/search?q=&limit=&channel_id=` | yes | - | Case-insensitive substring search over visible guild channels and DMs |

## Gateway events

WebSocket frames are JSON with `op` and `data` (except `hello`/`pong` which may be op-only):

- `hello` (server -> client)
- `ping` / `pong`
- `message` data: `Message`
- `reaction` data: `{message_id, emoji, count}`
- `dm` data: `Message`
- `notification` data: `Notification`

## Notes

- `Message` may have `channel_id` (guild channel), `dm_channel_id` (DM), and/or `thread_id` (thread message). Guild channel messages have `channel_id`; DM messages have `dm_channel_id`.
- Notification kinds used: `mention`, `dm`, `friend_request`.
