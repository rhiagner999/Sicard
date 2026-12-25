# Sicard Developer Platform (design)

**Status: designed, not yet implemented.** The schema exists in `0003_developer_platform.sql` so future work can build on stable tables without reshaping core data.

## Model

- **Application**: a developer-owned integration. Each application has a stable `client_id`, a hashed `client_secret`, and a list of OAuth2 redirect URIs. The owning user manages it.
- **Bot**: an application may have one bot user (`bot_user_id`). A bot is a normal `users` row that acts on behalf of the application. Bot actions are authorized by a bot token, not a human password.
- **Tokens** (`application_tokens`): scoped credentials tied to an application. `kind = 'bot'` tokens authenticate the bot gateway/session and REST calls. `kind = 'oauth2'` tokens represent delegated user access. Tokens are stored hashed; the plaintext is shown once at creation. Tokens may expire and can be revoked.
- **Scopes**: plain string scopes on tokens and grants (e.g. `messages.read`, `messages.write`, `guilds.members.read`). The server will enforce scopes on routes and on gateway event delivery.
- **Webhooks** (`webhooks`): an application-owned endpoint credential bound to a single channel. Posting with a webhook token creates a message in that channel without a full bot session. Webhooks are for outbound integrations; they do not receive gateway events.
- **OAuth2 grants** (`oauth2_grants`): record a user's consent for an application to act with specific scopes. One grant per (application, user).
- **Gateway sessions** (`gateway_sessions`): track bot gateway connections for presence, resumption, and debugging. The gateway will authenticate bots by token and deliver message/member events filtered by scopes and guild membership.

## Intended flow

1. Developer creates an application and receives a `client_id`/secret.
2. Developer creates a bot for the application; the server creates the bot user and issues a bot token.
3. Bot connects to the gateway with its token; the server records a gateway session and streams events (messages, membership changes) the bot is allowed to see.
4. For user-delegated access, the application runs OAuth2, stores a grant, and uses scoped tokens for REST calls.

## Not implemented

No routes, handlers, token issuance, OAuth2 flow, webhook execution, or bot gateway delivery exist yet. The existing user/guild/message/gateway APIs remain the only active surface.
