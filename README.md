# Sicard

Cross-platform chat app: one Rust core, a Tauri 2 shell for desktop and mobile, a React + TypeScript client, and an Axum API on Postgres. Voice and video are handled by a self-hosted LiveKit server (Apache 2.0).

## Layout

```
apps/
  desktop/            Tauri 2 app (React 19 + TypeScript + Vite)
    src/              React client
    src-tauri/        Rust shell, commands, bundling config
  server/             Axum API (auth, guilds, channels, messages, gateway, voice tokens)
crates/
  core/               Shared domain types + validation (used by client and server)
.github/workflows/    CI + desktop and mobile build matrices
docker-compose.yml    Postgres 16 + LiveKit for local development
```

## Stack

| Layer | Choice |
| --- | --- |
| Desktop / mobile shell | Tauri 2 (Rust) - Windows, macOS, Linux, Android, iOS |
| Client UI | React 19 + TypeScript + Vite |
| Server | Rust, Axum 0.8, Tokio |
| Database | Postgres 16 via sqlx (migrations in `apps/server/migrations`) |
| Realtime | WebSocket gateway at `/api/v1/gateway` |
| Voice / video | LiveKit, self-hosted (token endpoint at `/api/v1/channels/{id}/voice/token`) |

## Run it

```bash
# database + media server (optional for the API: it falls back to an in-memory store)
docker compose up -d

cp .env.example .env

# API
cargo run -p sicard-server          # http://localhost:8080/health

# client
npm --prefix apps/desktop install
npm --prefix apps/desktop run tauri dev
```

Without `DATABASE_URL` the server runs on an in-memory store and warns that data is lost on restart. With it set, it connects to Postgres and applies migrations on boot.

## API

| Method | Path | Notes |
| --- | --- | --- |
| GET | `/health` | reports the active storage backend |
| POST | `/api/v1/auth/register` | returns a JWT + user |
| POST | `/api/v1/auth/login` | returns a JWT + user |
| GET | `/api/v1/users/@me` | bearer token |
| GET/POST | `/api/v1/guilds` | list / create (creates `#general`) |
| GET/POST | `/api/v1/guilds/{guild_id}/channels` | list / create |
| GET/POST | `/api/v1/channels/{channel_id}/messages` | `?limit=&before=` |
| POST | `/api/v1/channels/{channel_id}/voice/token` | LiveKit join token, 501 until configured |
| GET | `/api/v1/gateway` | WebSocket: `hello`, `ping`/`pong`, `message` events |

## Builds

The desktop and mobile artifacts are produced by GitHub Actions, because macOS/iOS and Android need their own toolchains:

- `.github/workflows/ci.yml` - Rust tests, web build, Tauri `cargo check`
- `.github/workflows/desktop.yml` - Windows, macOS (universal), Linux bundles
- `.github/workflows/mobile.yml` - Android APK, iOS simulator build

Run them from the Actions tab (`workflow_dispatch`) or by pushing a `v*` tag.

## Design

UI screens, icons and branding are designed in Google Flow first and implemented here afterwards. The current screen is a placeholder.

## Licence

MIT
