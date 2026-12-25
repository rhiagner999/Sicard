# Sicard developer platform

Sicard has a Discord-style developer platform: you register an application, it gets a bot user and a
bot token, you can authorize it with OAuth2, and you can create webhooks that post into a channel
without a user token. Everything below is implemented in `apps/server/src/routes/dev/`.

Base URL in the examples: `http://localhost:8080`.

## 1. Create an application

```bash
curl -s -X POST http://localhost:8080/api/v1/applications \
  -H "authorization: Bearer $USER_TOKEN" \
  -H 'content-type: application/json' \
  -d '{"name":"Build Bot","description":"posts CI results","redirect_uris":["https://example.com/cb"]}'
```

The response is the only time you see the secrets:

```json
{
  "application": {
    "id": "e8d67895-c6fd-4ed1-a79a-68af45e4893a",
    "owner_id": "e81a5883-...",
    "name": "Build Bot",
    "client_id": "14ded17a52684b83a6950ac650442652",
    "bot_user_id": "35fa6383-54bf-4a54-8847-0ca0a80ef8ce",
    "redirect_uris": ["https://example.com/cb"]
  },
  "client_secret": "…",
  "bot_token": "…"
}
```

Every application gets a bot user (`is_bot: true`) whose username is derived from the application name.
`POST /api/v1/applications/{id}/bot-token` rotates the token and returns the new one once.

## 2. Add the bot to a guild

Bots are not in any guild until they are added:

```bash
curl -s -X POST http://localhost:8080/api/v1/bot/guilds/$GUILD_ID/join \
  -H "authorization: Bot $BOT_TOKEN"
```

From then on the bot appears as a member and the guild shows up in `GET /api/v1/bot/guilds`.

## 3. Call the API as the bot

All bot endpoints use `Authorization: Bot <token>`:

```bash
curl -s http://localhost:8080/api/v1/bot/@me -H "authorization: Bot $BOT_TOKEN"

curl -s -X POST http://localhost:8080/api/v1/bot/channels/$CHANNEL_ID/messages \
  -H "authorization: Bot $BOT_TOKEN" \
  -H 'content-type: application/json' \
  -d '{"content":"Build #412 passed"}'
```

## 4. Gateway (real time)

`GET /api/v1/gateway` speaks JSON over WebSocket. The first frame is `{"op":"hello"}`; send
`{"op":"ping"}` and you get `{"op":"pong"}`. Message, reaction, DM, notification and voice events are
pushed as `{"op":"message","data":{...}}` and friends.

```js
// Node 22, built-in WebSocket
const ws = new WebSocket("ws://localhost:8080/api/v1/gateway");
ws.onmessage = (event) => {
  const frame = JSON.parse(event.data);
  if (frame.op === "message") {
    console.log(frame.data.author_name, ":", frame.data.content);
  }
};
```

## 5. Webhooks

A webhook posts into one channel without any user token:

```bash
curl -s -X POST http://localhost:8080/api/v1/webhooks \
  -H "authorization: Bearer $USER_TOKEN" \
  -H 'content-type: application/json' \
  -d '{"channel_id":"'"$CHANNEL_ID"'","name":"CI"}'
```

The response contains `id` and `token`. Execute it (no auth at all):

```bash
curl -s -X POST http://localhost:8080/api/v1/webhooks/$WEBHOOK_ID/$WEBHOOK_TOKEN \
  -H 'content-type: application/json' \
  -d '{"content":"deployed via webhook"}'
```

## 6. OAuth2

Scopes: `identity.read`, `guilds.read`, `messages.read`, `messages.write`, `bot`.

Consent screen data:

```bash
curl -s "http://localhost:8080/api/v1/oauth2/authorize?client_id=$CLIENT_ID&redirect_uri=https://example.com/cb&scope=bot%20messages.read" \
  -H "authorization: Bearer $USER_TOKEN"
```

The user approves:

```bash
curl -s -X POST http://localhost:8080/api/v1/oauth2/authorize \
  -H "authorization: Bearer $USER_TOKEN" \
  -H 'content-type: application/json' \
  -d '{"client_id":"'"$CLIENT_ID"'","redirect_uri":"https://example.com/cb","scopes":["bot","messages.read"],"state":"xyz"}'
# -> {"code":"…","state":"xyz"}
```

Exchange it for a one-hour access token:

```bash
curl -s -X POST http://localhost:8080/api/v1/oauth2/token \
  -H 'content-type: application/json' \
  -d '{"client_id":"'"$CLIENT_ID"'","client_secret":"'"$CLIENT_SECRET"'","code":"'"$CODE"'","redirect_uri":"https://example.com/cb"}'
```

Inspect the grant with `GET /api/v1/oauth2/@me` using `Authorization: Bearer <access_token>`.

## Security notes

- Tokens are stored as opaque strings in this first slice. Before production they must be hashed
  (the column is named `bot_token_hash` for that reason) and the bot API should rate limit per token.
- Webhook tokens are bearer secrets in the URL; treat them like passwords.
- A bot can only read or post in channels of guilds it has joined.
