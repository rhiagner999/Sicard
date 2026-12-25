# Sicard bot API reference

All endpoints are JSON. Two authentication schemes are used:

| Scheme | Header | Used by |
| --- | --- | --- |
| User | `Authorization: Bearer <jwt>` | the client app |
| Bot | `Authorization: Bot <token>` | applications |

## Applications

| Method | Path | Auth | Body | Response |
| --- | --- | --- | --- | --- |
| POST | `/api/v1/applications` | user | `{name, description?, redirect_uris?}` | `ApplicationWithSecret` (secrets shown once) |
| GET | `/api/v1/applications` | user | - | `[Application]` |
| GET | `/api/v1/applications/{id}` | user (owner) | - | `Application` |
| PATCH | `/api/v1/applications/{id}` | user (owner) | `{name?, description?, icon_url?, redirect_uris?}` | `Application` |
| DELETE | `/api/v1/applications/{id}` | user (owner) | - | 204 |
| POST | `/api/v1/applications/{id}/bot-token` | user (owner) | - | `ApplicationWithSecret` (new bot token) |
| GET | `/api/v1/applications/{id}/webhooks` | user (owner) | - | `[Webhook]` |

## Webhooks

| Method | Path | Auth | Body | Response |
| --- | --- | --- | --- | --- |
| POST | `/api/v1/webhooks` | user | `{channel_id, name}` | `Webhook` |
| DELETE | `/api/v1/webhooks/{id}` | user (owner) | - | 204 |
| POST | `/api/v1/webhooks/{id}/{token}` | none | `{content, username?, avatar_url?}` | `Message` |

## OAuth2

| Method | Path | Auth | Body | Response |
| --- | --- | --- | --- | --- |
| GET | `/api/v1/oauth2/authorize` | user | query: `client_id, redirect_uri, scope, state` | consent info |
| POST | `/api/v1/oauth2/authorize` | user | `{client_id, redirect_uri, scopes, state?}` | `{code, state}` |
| POST | `/api/v1/oauth2/token` | none | `{client_id, client_secret, code, redirect_uri}` | `OAuth2TokenResponse` |
| GET | `/api/v1/oauth2/@me` | OAuth bearer | - | `{application, user, scopes}` |

Scopes: `identity.read`, `guilds.read`, `messages.read`, `messages.write`, `bot`.

## Bot endpoints

| Method | Path | Auth | Body | Response |
| --- | --- | --- | --- | --- |
| GET | `/api/v1/bot/@me` | bot | - | `BotInfo` |
| GET | `/api/v1/bot/guilds` | bot | - | `[Guild]` |
| POST | `/api/v1/bot/guilds/{guild_id}/join` | bot | - | 204 |
| GET | `/api/v1/bot/channels/{channel_id}/messages` | bot | - | `[Message]` |
| POST | `/api/v1/bot/channels/{channel_id}/messages` | bot | `{content}` | `Message` |

A bot gets `403` on a channel whose guild it has not joined.

## Gateway events

Connect: `GET /api/v1/gateway` (WebSocket). Frames are JSON objects with `op` and `data`.

| op | data |
| --- | --- |
| `hello` | `{}` on connect |
| `pong` | reply to `{"op":"ping"}` |
| `message` | a `Message` (new message in a channel) |
| `reaction` | `{message_id, emoji, count}` |
| `dm` | a `Message` with `dm_channel_id` set |
| `notification` | a `Notification` |
| `voice_join`, `voice_leave`, `voice_state` | a `VoiceState` |

Example message frame:

```json
{
  "op": "message",
  "data": {
    "id": "9e14d60e-ad7e-4093-8a04-e36ddd950913",
    "channel_id": "c1fe9f38-dcdf-4caa-b7a3-1dc545c5e9d9",
    "author_id": "35fa6383-54bf-4a54-8847-0ca0a80ef8ce",
    "author_name": "build-bot",
    "content": "hello from the bot",
    "created_at": "2026-12-25T10:22:41.123456Z",
    "attachments": [],
    "reactions": []
  }
}
```
