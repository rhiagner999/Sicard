//! Environment-driven server configuration.

use std::env;

/// Runtime configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    /// Address to bind the HTTP server to (`BIND_ADDR`).
    pub bind_addr: String,
    /// Postgres connection string; when absent the in-memory backend is used (`DATABASE_URL`).
    pub database_url: Option<String>,
    /// Secret used to sign JWTs (`JWT_SECRET`).
    pub jwt_secret: String,
    /// LiveKit WebSocket URL (`LIVEKIT_URL`).
    pub livekit_url: Option<String>,
    /// LiveKit API key / JWT issuer (`LIVEKIT_API_KEY`).
    pub livekit_api_key: Option<String>,
    /// LiveKit API secret / JWT signing secret (`LIVEKIT_API_SECRET`).
    pub livekit_api_secret: Option<String>,
    /// Directory where uploaded files are stored (`UPLOAD_DIR`).
    pub upload_dir: String,
}

impl Config {
    /// Reads configuration from the process environment.
    pub fn from_env() -> Self {
        Self {
            bind_addr: env::var("BIND_ADDR")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| "0.0.0.0:8080".to_owned()),
            database_url: env_opt("DATABASE_URL"),
            jwt_secret: env::var("JWT_SECRET")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| "dev-secret-change-me".to_owned()),
            livekit_url: env_opt("LIVEKIT_URL"),
            livekit_api_key: env_opt("LIVEKIT_API_KEY"),
            livekit_api_secret: env_opt("LIVEKIT_API_SECRET"),
            upload_dir: env::var("UPLOAD_DIR")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| "./data/uploads".to_owned()),
        }
    }
}

/// Returns an environment variable unless it is unset or empty.
fn env_opt(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.trim().is_empty())
}
