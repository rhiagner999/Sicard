# Voice

Sicard voice channels use [LiveKit](https://livekit.io/) for media transport.
The server stores voice *presence* (who is in which voice channel, plus
mute/deafen state) and mints short-lived LiveKit access tokens. Actual audio/video
is handled by LiveKit, not by this server.

## Configuration

Voice join/token endpoints return `501 Not Implemented` unless LiveKit is
configured:

- `LIVEKIT_URL` – LiveKit server URL returned to clients (e.g. `wss://livekit.example.com`)
- `LIVEKIT_API_KEY` – LiveKit API key (used as the JWT `iss`)
- `LIVEKIT_API_SECRET` – LiveKit API secret (used to sign HS256 JWTs)

Tokens are signed server-side with a 6-hour expiry and grant `roomJoin` for the
channel's room. The room name is the channel UUID.

## Data model

`VoiceState` (JSON, `snake_case`):

```json
{
  "user_id": "uuid",
  "username": "alice",
  "channel_id": "uuid",
  "muted": false,
  "deafened": false,
  "joined_at": "2026-01-01T00:00:00Z"
}
```

Presence is unique per user (a user can be in at most one voice channel at a
time). Joining another channel replaces the previous state.

## HTTP endpoints

All endpoints require authentication (`Authorization: Bearer <token>`).

### `POST /api/v1/channels/{channel_id}/voice/token`

Mints a LiveKit join token for an existing channel. Does **not** record presence.

- **200**: `VoiceJoinResponse`
- **404**: channel not found
- **501**: LiveKit not configured

Response:

```json
{
  "url": "wss://livekit.example.com",
  "token": "<jwt>",
  "room": "<channel_id>"
}
```

### `POST /api/v1/channels/{channel_id}/voice/join`

Joins a voice channel. Requires the channel to be a `voice` channel and the
caller to have `CONNECT` permission (resolved with channel overwrites).

Effects:
- records/updates presence (`muted=false`, `deafened=false` on join)
- broadcasts a `voice_join` gateway event
- returns a LiveKit join token

- **200**: `VoiceJoinResponse`
- **400**: channel is not a voice channel
- **403**: missing `CONNECT`
- **404**: channel not found / not a member
- **501**: LiveKit not configured

### `POST /api/v1/channels/{channel_id}/voice/leave`

Leaves voice (clears the caller's current voice presence). The `channel_id` in
the path identifies the channel being left; presence is cleared for the calling
user.

Effects:
- clears presence
- broadcasts a `voice_leave` gateway event when a state was cleared

- **204**: left (idempotent; no-op if not in voice)
- **404**: channel not found

### `PATCH /api/v1/channels/{channel_id}/voice/state`

Updates the caller's self mute/deafen state. The caller must already be present
in the given voice channel.

Request body:

```json
{
  "muted": true,
  "deafened": false
}
```

Effects:
- updates stored presence
- broadcasts a `voice_state` gateway event

- **200**: updated `VoiceState`
- **400**: channel is not a voice channel
- **403**: missing `CONNECT`
- **404**: channel not found or caller not in that voice channel

### `GET /api/v1/channels/{channel_id}/voice/states`

Lists current voice presence for a channel. Requires `VIEW_CHANNEL` permission.

- **200**: `VoiceState[]` (ordered by `joined_at`, then `user_id`)
- **403**: missing `VIEW_CHANNEL`
- **404**: channel not found / not a member

## Gateway events

Voice presence changes are broadcast over `/api/v1/gateway` as normal gateway
events (`{"op": "<name>", "data": ...}`):

| `op` | `data` | When |
|---|---|---|
| `voice_join` | `VoiceState` | User joined a voice channel |
| `voice_state` | `VoiceState` | User updated mute/deafen (or presence was refreshed) |
| `voice_leave` | `VoiceState` | User left a voice channel |

Clients should treat `voice_join`/`voice_state` as an upsert for
`(channel_id, user_id)` and `voice_leave` as a removal.

## Notes

- Permission checks use the channel permission resolver (`CONNECT` for
  join/update, `VIEW_CHANNEL` for listing), so channel overwrites apply.
- The server does not proxy media; clients connect directly to LiveKit using the
  returned `url` and `token`.
- Presence is stored in the active repo backend (in-memory or Postgres) via the
  `voice_states` table/repo methods.
