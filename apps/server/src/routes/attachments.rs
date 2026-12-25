//! Attachment upload and download endpoints.

use axum::{
    body::Body,
    extract::{Multipart, Path, State},
    http::{header, HeaderValue, StatusCode},
    response::Response,
    Json,
};
use sicard_core::{Attachment, Permissions};
use tokio::fs;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024; // 10 MB

fn allowed_content_type(ct: &str) -> bool {
    matches!(
        ct,
        "image/png"
            | "image/jpeg"
            | "image/gif"
            | "image/webp"
            | "application/pdf"
            | "text/plain"
            | "application/zip"
            | "audio/mpeg"
            | "video/mp4"
    )
}

/// Sanitize a user-provided filename for storage (keep basename, strip control chars).
fn sanitize_filename(name: &str) -> String {
    let base = std::path::Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let mut out: String = base
        .chars()
        .filter(|c| !c.is_control() && *c != '/' && *c != '\\')
        .collect();
    if out.is_empty() {
        out = "file".to_owned();
    }
    // limit length
    if out.len() > 180 {
        out = out.chars().take(180).collect();
    }
    out
}

async fn require_channel_perm(
    state: &AppState,
    channel_id: Uuid,
    user_id: Uuid,
    perm: Permissions,
) -> Result<sicard_core::Channel, ApiError> {
    let channel = state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    let is_member = state
        .repo
        .is_member(channel.guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !is_member {
        return Err(ApiError::Forbidden("you are not a member of this guild".to_owned()));
    }
    let perms = state
        .repo
        .member_permissions(channel.guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(perm) {
        return Err(ApiError::Forbidden("missing required permission".to_owned()));
    }
    Ok(channel)
}

/// Uploads a file as an attachment to a channel.
pub async fn upload_attachment(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Attachment>), ApiError> {
    // Need SEND_MESSAGES and ATTACH_FILES.
    let _channel = require_channel_perm(
        &state,
        channel_id,
        user_id,
        Permissions::SEND_MESSAGES | Permissions::ATTACH_FILES,
    )
    .await?;

    let mut file_name: Option<String> = None;
    let mut content_type: Option<String> = None;
    let mut data: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadRequest(format!("invalid multipart data: {e}")))?
    {
        if field.name() != Some("file") {
            continue;
        }
        file_name = field.file_name().map(|s| s.to_owned());
        content_type = field.content_type().map(|s| s.to_owned());
        let bytes = field
            .bytes()
            .await
            .map_err(|e| ApiError::BadRequest(format!("failed to read upload: {e}")))?;
        if bytes.len() > MAX_UPLOAD_BYTES {
            return Err(ApiError::PayloadTooLarge(format!(
                "file exceeds maximum size of {} bytes",
                MAX_UPLOAD_BYTES
            )));
        }
        data = Some(bytes.to_vec());
        break;
    }

    let data = data.ok_or_else(|| ApiError::BadRequest("missing 'file' field".to_owned()))?;
    if data.is_empty() {
        return Err(ApiError::BadRequest("file is empty".to_owned()));
    }
    let filename = sanitize_filename(file_name.as_deref().unwrap_or("file"));
    let content_type = content_type.unwrap_or_else(|| "application/octet-stream".to_owned());
    if !allowed_content_type(&content_type) {
        return Err(ApiError::UnsupportedMediaType(format!(
            "content type '{}' is not allowed",
            content_type
        )));
    }

    // Ensure upload dir exists.
    let upload_dir = std::path::PathBuf::from(&state.config.upload_dir);
    fs::create_dir_all(&upload_dir)
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("failed to create upload dir: {e}")))?;

    let attachment_id = Uuid::new_v4();
    let disk_name = format!("{}-{}", attachment_id, filename);
    let disk_path = upload_dir.join(&disk_name);

    // Write file to disk.
    let mut file = fs::File::create(&disk_path)
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("failed to create upload file: {e}")))?;
    file.write_all(&data)
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("failed to write upload file: {e}")))?;
    file.flush()
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("failed to flush upload file: {e}")))?;

    let storage_path = disk_path.to_string_lossy().to_string();
    let attachment = state
        .repo
        .create_attachment(
            attachment_id,
            channel_id,
            user_id,
            filename,
            content_type,
            data.len() as i64,
            storage_path,
        )
        .await
        .map_err(api_error_from_repo)?;

    Ok((StatusCode::CREATED, Json(attachment)))
}

/// Downloads an attachment by id (members of the channel's guild only).
pub async fn get_attachment(
    State(state): State<AppState>,
    Path(attachment_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Response, ApiError> {
    let attachment = state
        .repo
        .get_attachment(attachment_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;

    // Check membership in the attachment's channel guild.
    let channel = state
        .repo
        .get_channel(attachment.channel_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    let is_member = state
        .repo
        .is_member(channel.guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !is_member {
        return Err(ApiError::Forbidden("you are not a member of this guild".to_owned()));
    }

    // We need the storage path; the repo trait doesn't expose it. For the memory backend
    // files are on disk with a deterministic name; for pg we stored storage_path but don't
    // return it. Instead, look up the file by scanning the upload dir for the id prefix.
    let upload_dir = std::path::PathBuf::from(&state.config.upload_dir);
    let prefix = format!("{}-", attachment.id);
    let mut found_path: Option<std::path::PathBuf> = None;
    let mut rd = fs::read_dir(&upload_dir)
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("failed to read upload dir: {e}")))?;
    while let Some(entry) = rd
        .next_entry()
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("failed to read upload dir entry: {e}")))?
    {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&prefix) {
            found_path = Some(entry.path());
            break;
        }
    }
    let path = found_path.ok_or(ApiError::NotFound)?;

    let bytes = fs::read(&path)
        .await
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("failed to read attachment file: {e}")))?;

    let mut resp = Response::new(Body::from(bytes));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&attachment.content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    let disposition = format!("inline; filename=\"{}\"", attachment.filename.replace('"', "_"));
    if let Ok(val) = HeaderValue::from_str(&disposition) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, val);
    }
    Ok(resp)
}
