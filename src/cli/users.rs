use anyhow::{anyhow, Context, Result};
use clap::Subcommand;
use matrix_sdk::ruma::UserId;

use crate::{output, session::load_session};

#[derive(Debug, Subcommand)]
pub enum UsersCmd {
    /// Show current user info
    Whoami,
    /// Get a user's profile
    Profile {
        user_id: Option<String>,
    },
    /// Set your display name
    SetName { display_name: String },
    /// Set your avatar
    SetAvatar { mxc_url: String },
    /// Search for users
    Search {
        term: String,
        #[arg(short = 'l', long, default_value = "10")]
        limit: u32,
    },
    /// Get presence status for a user
    Presence {
        user_id: Option<String>,
    },
    /// Set your presence (online|offline|unavailable)
    SetPresence {
        state: String,
        #[arg(short = 'm', long)]
        message: Option<String>,
    },
    /// Get account data by type
    AccountData { r#type: String },
    /// Set account data
    SetAccountData {
        r#type: String,
        json_content: String,
    },
    /// List your devices
    Devices,
    /// Set a device's display name
    SetDeviceName {
        device_id: String,
        name: String,
    },
    /// Delete a device
    DeleteDevice {
        device_id: String,
        #[arg(short = 'p', long)]
        password: String,
    },
    /// List third-party identifiers
    #[clap(name = "3pids")]
    ThirdPartyIds,
}

pub async fn handle(cmd: UsersCmd) -> Result<()> {
    let session = load_session()?;
    let client = crate::get_client(&session).await?;

    match cmd {
        UsersCmd::Whoami => {
            let sp = output::spinner("Fetching...");
            let whoami = client.whoami().await.context("whoami failed")?;
            sp.finish_and_clear();
            let device_id_str = whoami
                .device_id
                .as_deref()
                .map(|d| d.as_str())
                .unwrap_or("(none)");
            output::kv(&[
                ("User ID", whoami.user_id.as_str()),
                ("Device ID", device_id_str),
                ("Homeserver", &session.homeserver_url),
            ]);
        }

        UsersCmd::Profile { user_id } => {
            let uid_str = user_id.as_deref().unwrap_or(&session.user_id);
            let uid = UserId::parse(uid_str).context("Invalid user ID")?;
            let sp = output::spinner("Fetching profile...");
            let profile = client
                .account()
                .fetch_user_profile_of(&uid)
                .await
                .context("Failed to fetch profile")?;
            sp.finish_and_clear();
            output::kv(&[
                ("User ID", uid_str),
                (
                    "Display Name",
                    profile.displayname.as_deref().unwrap_or("(none)"),
                ),
                (
                    "Avatar URL",
                    profile
                        .avatar_url
                        .as_deref()
                        .map(|u| u.as_str())
                        .unwrap_or("(none)"),
                ),
            ]);
        }

        UsersCmd::SetName { display_name } => {
            let sp = output::spinner("Updating display name...");
            client
                .account()
                .set_display_name(Some(&display_name))
                .await
                .context("Failed to set display name")?;
            sp.finish_and_clear();
            output::success(&format!("Display name set to '{}'", display_name));
        }

        UsersCmd::SetAvatar { mxc_url } => {
            use matrix_sdk::ruma::OwnedMxcUri;
            let mxc = OwnedMxcUri::from(mxc_url.as_str());
            let sp = output::spinner("Updating avatar...");
            client
                .account()
                .set_avatar_url(Some(&mxc))
                .await
                .context("Failed to set avatar")?;
            sp.finish_and_clear();
            output::success(&format!("Avatar set to {}", mxc_url));
        }

        UsersCmd::Search { term, limit } => {
            let sp = output::spinner("Searching users...");
            let resp = client
                .search_users(&term, limit as u64)
                .await
                .context("Failed to search users")?;
            sp.finish_and_clear();

            let rows: Vec<Vec<String>> = resp
                .results
                .iter()
                .map(|u| {
                    vec![
                        u.user_id.to_string(),
                        u.display_name.as_deref().unwrap_or("(none)").to_string(),
                        u.avatar_url
                            .as_deref()
                            .map(|u| u.as_str())
                            .unwrap_or("(none)")
                            .to_string(),
                    ]
                })
                .collect();
            output::table(&["User ID", "Display Name", "Avatar"], rows);
        }

        UsersCmd::Presence { user_id } => {
            let uid_str = user_id.unwrap_or_else(|| session.user_id.clone());

            let url = format!(
                "{}/_matrix/client/v3/presence/{}/status",
                session.homeserver_url, uid_str
            );
            let http_client = reqwest::Client::new();
            let resp = http_client
                .get(&url)
                .bearer_auth(&session.access_token)
                .send()
                .await
                .context("Failed to fetch presence")?;

            if resp.status().is_success() {
                let body: serde_json::Value = resp.json().await?;
                let presence = body
                    .get("presence")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                let status_msg = body
                    .get("status_msg")
                    .and_then(|v| v.as_str())
                    .unwrap_or("(none)");
                let last_active = body
                    .get("last_active_ago")
                    .and_then(|v| v.as_i64())
                    .map(|ms| format!("{}s ago", ms / 1000))
                    .unwrap_or_else(|| "(unknown)".to_string());
                output::kv(&[
                    ("User ID", &uid_str),
                    ("Presence", presence),
                    ("Status Message", status_msg),
                    ("Last Active", &last_active),
                ]);
            } else {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("Server returned {}: {}", status, body));
            }
        }

        UsersCmd::SetPresence { state, message } => {
            use matrix_sdk::ruma::{
                api::client::presence::set_presence::v3::Request as SetPresenceReq,
                presence::PresenceState,
            };

            let presence_state = match state.as_str() {
                "online" => PresenceState::Online,
                "offline" => PresenceState::Offline,
                "unavailable" => PresenceState::Unavailable,
                _ => {
                    return Err(anyhow!(
                        "Invalid presence state '{}'. Use: online|offline|unavailable",
                        state
                    ))
                }
            };

            let uid = UserId::parse(&session.user_id).context("Invalid user ID in session")?;
            let mut req = SetPresenceReq::new(uid.to_owned(), presence_state);
            req.status_msg = message.clone();

            let sp = output::spinner("Setting presence...");
            client.send(req, None).await.context("Failed to set presence")?;
            sp.finish_and_clear();
            output::success(&format!("Presence set to '{}'", state));
        }

        UsersCmd::AccountData { r#type } => {
            let url = format!(
                "{}/_matrix/client/v3/user/{}/account_data/{}",
                session.homeserver_url, session.user_id, r#type
            );
            let http_client = reqwest::Client::new();
            let resp = http_client
                .get(&url)
                .bearer_auth(&session.access_token)
                .send()
                .await
                .context("Failed to fetch account data")?;

            if resp.status().is_success() {
                let body: serde_json::Value = resp.json().await?;
                println!("{}", serde_json::to_string_pretty(&body)?);
            } else {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("Server returned {}: {}", status, body));
            }
        }

        UsersCmd::SetAccountData { r#type, json_content } => {
            let content: serde_json::Value =
                serde_json::from_str(&json_content).context("Invalid JSON")?;
            let url = format!(
                "{}/_matrix/client/v3/user/{}/account_data/{}",
                session.homeserver_url, session.user_id, r#type
            );
            let sp = output::spinner("Setting account data...");
            let http_client = reqwest::Client::new();
            let resp = http_client
                .put(&url)
                .bearer_auth(&session.access_token)
                .json(&content)
                .send()
                .await
                .context("Failed to set account data")?;
            sp.finish_and_clear();
            if resp.status().is_success() {
                output::success(&format!("Account data '{}' updated.", r#type));
            } else {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("Server returned {}: {}", status, body));
            }
        }

        UsersCmd::Devices => {
            let sp = output::spinner("Fetching devices...");
            let resp = client.devices().await.context("Failed to fetch devices")?;
            sp.finish_and_clear();

            let rows: Vec<Vec<String>> = resp
                .devices
                .iter()
                .map(|d| {
                    vec![
                        d.device_id.to_string(),
                        d.display_name.as_deref().unwrap_or("(none)").to_string(),
                        d.last_seen_ip
                            .as_deref()
                            .unwrap_or("(unknown)")
                            .to_string(),
                        d.last_seen_ts
                            .map(|ts| {
                                chrono::DateTime::from_timestamp_millis(
                                    i64::from(ts.get()),
                                )
                                .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                                .unwrap_or_else(|| ts.get().to_string())
                            })
                            .unwrap_or_else(|| "(unknown)".to_string()),
                    ]
                })
                .collect();
            output::table(&["Device ID", "Name", "Last IP", "Last Seen"], rows);
        }

        UsersCmd::SetDeviceName { device_id, name } => {
            use matrix_sdk::ruma::DeviceId;
            let did: &DeviceId = device_id.as_str().into();
            let sp = output::spinner("Updating device name...");
            client
                .rename_device(did, &name)
                .await
                .context("Failed to update device name")?;
            sp.finish_and_clear();
            output::success(&format!("Device {} name set to '{}'", device_id, name));
        }

        UsersCmd::DeleteDevice { device_id, password } => {
            use matrix_sdk::ruma::{
                api::client::uiaa::{AuthData, Password, UserIdentifier},
                DeviceId, OwnedDeviceId,
            };

            let did: &DeviceId = device_id.as_str().into();
            let owned_did: OwnedDeviceId = did.to_owned();

            let sp = output::spinner("Deleting device...");
            // First attempt without auth
            match client.delete_devices(&[owned_did.clone()], None).await {
                Ok(_) => {
                    sp.finish_and_clear();
                    output::success(&format!("Deleted device {}", device_id));
                }
                Err(e) => {
                    sp.finish_and_clear();
                    if e.as_uiaa_response().is_some() {
                        // Retry with password auth
                        let auth = AuthData::Password(Password::new(
                            UserIdentifier::UserIdOrLocalpart(session.user_id.clone()),
                            password.clone(),
                        ));
                        let sp2 = output::spinner("Authenticating and deleting...");
                        client
                            .delete_devices(&[owned_did], Some(auth))
                            .await
                            .context("Failed to delete device")?;
                        sp2.finish_and_clear();
                        output::success(&format!("Deleted device {}", device_id));
                    } else {
                        return Err(anyhow!("Failed to delete device: {}", e));
                    }
                }
            }
        }

        UsersCmd::ThirdPartyIds => {
            let sp = output::spinner("Fetching 3PIDs...");
            let resp = client
                .account()
                .get_3pids()
                .await
                .context("Failed to fetch 3PIDs")?;
            sp.finish_and_clear();

            if resp.threepids.is_empty() {
                output::info("No third-party identifiers found.");
            } else {
                let rows: Vec<Vec<String>> = resp
                    .threepids
                    .iter()
                    .map(|p| {
                        vec![
                            p.medium.to_string(),
                            p.address.clone(),
                            chrono::DateTime::from_timestamp(
                                i64::from(p.added_at.get()) / 1000,
                                0,
                            )
                            .map(|d| d.format("%Y-%m-%d").to_string())
                            .unwrap_or_else(|| "(unknown)".to_string()),
                        ]
                    })
                    .collect();
                output::table(&["Medium", "Address", "Added At"], rows);
            }
        }
    }
    Ok(())
}
