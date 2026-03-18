use anyhow::{anyhow, Context, Result};
use clap::Subcommand;
use mime::Mime;
use std::path::{Path, PathBuf};

use crate::{output, session::load_session};

#[derive(Debug, Subcommand)]
pub enum MediaCmd {
    /// Upload a file to the media server
    Upload {
        file_path: String,
        #[arg(short = 'n', long)]
        name: Option<String>,
        #[arg(short = 't', long)]
        mime_type: Option<String>,
    },
    /// Send an image to a room
    SendImage {
        room_id: String,
        file_path: String,
        #[arg(short = 'n', long)]
        name: Option<String>,
    },
    /// Send a file to a room
    SendFile {
        room_id: String,
        file_path: String,
        #[arg(short = 'n', long)]
        name: Option<String>,
    },
    /// Get the HTTP URL for an MXC URI
    Url { mxc_uri: String },
    /// Download media from an MXC URI
    Download {
        mxc_uri: String,
        dest_path: Option<String>,
    },
}

pub async fn handle(cmd: MediaCmd) -> Result<()> {
    let session = load_session()?;
    let client = crate::get_client(&session).await?;

    match cmd {
        MediaCmd::Upload {
            file_path,
            name,
            mime_type,
        } => {
            let path = Path::new(&file_path);
            let data =
                std::fs::read(path).with_context(|| format!("Failed to read file: {}", file_path))?;
            let file_name = name.unwrap_or_else(|| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("upload")
                    .to_string()
            });
            let mime: Mime = mime_type
                .map(|m| m.parse::<Mime>().context("Invalid MIME type"))
                .transpose()?
                .unwrap_or_else(|| mime_guess::from_path(path).first_or_octet_stream());

            let sp = output::spinner(&format!("Uploading {}...", file_name));
            let response = client
                .media()
                .upload(&mime, data, None)
                .await
                .context("Failed to upload media")?;
            sp.finish_and_clear();
            output::success(&format!("Uploaded: {}", response.content_uri));
            println!("MXC URI: {}", response.content_uri);
        }

        MediaCmd::SendImage {
            room_id,
            file_path,
            name,
        } => {
            use matrix_sdk::ruma::{
                events::room::message::{ImageMessageEventContent, RoomMessageEventContent},
                RoomId,
            };

            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let sp = output::spinner("Syncing...");
            client.sync_once(matrix_sdk::config::SyncSettings::default()).await.context("Sync failed")?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let path = Path::new(&file_path);
            let data = std::fs::read(path)
                .with_context(|| format!("Failed to read file: {}", file_path))?;

            let file_name = name.unwrap_or_else(|| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("image")
                    .to_string()
            });
            let mime: Mime = mime_guess::from_path(path).first_or_octet_stream();

            let sp = output::spinner(&format!("Uploading {}...", file_name));
            let upload_resp = client
                .media()
                .upload(&mime, data, None)
                .await
                .context("Failed to upload image")?;

            let content = RoomMessageEventContent::new(
                matrix_sdk::ruma::events::room::message::MessageType::Image(
                    ImageMessageEventContent::plain(
                        file_name.clone(),
                        upload_resp.content_uri.clone(),
                    ),
                ),
            );
            let resp = room.send(content).await.context("Failed to send image")?;
            sp.finish_and_clear();
            output::success(&format!("Sent image {}: {}", file_name, resp.event_id));
        }

        MediaCmd::SendFile {
            room_id,
            file_path,
            name,
        } => {
            use matrix_sdk::ruma::{
                events::room::message::{FileMessageEventContent, RoomMessageEventContent},
                RoomId,
            };

            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let sp = output::spinner("Syncing...");
            client.sync_once(matrix_sdk::config::SyncSettings::default()).await.context("Sync failed")?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let path = Path::new(&file_path);
            let data = std::fs::read(path)
                .with_context(|| format!("Failed to read file: {}", file_path))?;

            let file_name = name.unwrap_or_else(|| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("file")
                    .to_string()
            });
            let mime: Mime = mime_guess::from_path(path).first_or_octet_stream();

            let sp = output::spinner(&format!("Uploading {}...", file_name));
            let upload_resp = client
                .media()
                .upload(&mime, data, None)
                .await
                .context("Failed to upload file")?;

            let content = RoomMessageEventContent::new(
                matrix_sdk::ruma::events::room::message::MessageType::File(
                    FileMessageEventContent::plain(
                        file_name.clone(),
                        upload_resp.content_uri.clone(),
                    ),
                ),
            );
            let resp = room.send(content).await.context("Failed to send file")?;
            sp.finish_and_clear();
            output::success(&format!("Sent file {}: {}", file_name, resp.event_id));
        }

        MediaCmd::Url { mxc_uri } => {
            let mxc = mxc_uri
                .strip_prefix("mxc://")
                .ok_or_else(|| anyhow!("Invalid MXC URI: must start with mxc://"))?;
            let url = format!(
                "{}/_matrix/client/v1/media/download/{}",
                session.homeserver_url, mxc
            );
            println!("{}", url);
        }

        MediaCmd::Download { mxc_uri, dest_path } => {
            let mxc = mxc_uri
                .strip_prefix("mxc://")
                .ok_or_else(|| anyhow!("Invalid MXC URI: must start with mxc://"))?;

            let dest = if let Some(p) = dest_path {
                PathBuf::from(p)
            } else {
                let media_id = mxc.split('/').last().unwrap_or("download");
                PathBuf::from(media_id)
            };

            let url = format!(
                "{}/_matrix/client/v1/media/download/{}",
                session.homeserver_url, mxc
            );

            let sp = output::spinner(&format!("Downloading to {}...", dest.display()));
            let http_client = reqwest::Client::new();
            let resp = http_client
                .get(&url)
                .bearer_auth(&session.access_token)
                .send()
                .await
                .context("Failed to download media")?;

            if !resp.status().is_success() {
                sp.finish_and_clear();
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("Server returned {}: {}", status, body));
            }

            let bytes = resp.bytes().await.context("Failed to read response body")?;
            std::fs::write(&dest, &bytes)
                .with_context(|| format!("Failed to write to {}", dest.display()))?;
            sp.finish_and_clear();
            output::success(&format!(
                "Downloaded {} bytes to {}",
                bytes.len(),
                dest.display()
            ));
        }
    }
    Ok(())
}
