use anyhow::{anyhow, Context, Result};
use clap::Subcommand;
use matrix_sdk::Client;

use crate::{output, session::load_session};

#[derive(Debug, Subcommand)]
pub enum ServerCmd {
    /// Get server information
    Info,
    /// Get supported Matrix versions for a server
    Versions {
        #[arg(short = 's', long)]
        server: String,
    },
    /// Get server capabilities
    Capabilities,
    /// Fetch the well-known for a domain
    WellKnown { domain: String },
    /// List public rooms on the server
    PublicRooms {
        term: Option<String>,
        #[arg(short = 'l', long, default_value = "20")]
        limit: u32,
        #[arg(short = 's', long)]
        server: Option<String>,
    },
    /// Get TURN server info
    Turn,
}

pub async fn handle(cmd: ServerCmd) -> Result<()> {
    let session = load_session()?;
    let client = crate::get_client(&session).await?;

    match cmd {
        ServerCmd::Info => {
            let sp = output::spinner("Fetching server info...");
            let url = format!("{}/_matrix/client/versions", session.homeserver_url);
            let http_client = reqwest::Client::new();
            let resp = http_client
                .get(&url)
                .send()
                .await
                .context("Failed to fetch server versions")?;
            sp.finish_and_clear();

            if resp.status().is_success() {
                let body: serde_json::Value = resp.json().await?;
                let versions = body
                    .get("versions")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_else(|| "(none)".to_string());

                output::kv(&[
                    ("Homeserver", &session.homeserver_url),
                    ("Supported Versions", &versions),
                ]);

                if let Some(unstable) =
                    body.get("unstable_features").and_then(|v| v.as_object())
                {
                    println!("\nUnstable features:");
                    for (key, val) in unstable {
                        println!("  {}: {}", key, val);
                    }
                }
            } else {
                return Err(anyhow!("Server returned: {}", resp.status()));
            }
        }

        ServerCmd::Versions { server } => {
            let sp = output::spinner("Fetching versions...");
            let url = format!("{}/_matrix/client/versions", server);
            let http_client = reqwest::Client::new();
            let resp = http_client
                .get(&url)
                .send()
                .await
                .context("Failed to fetch versions")?;
            sp.finish_and_clear();

            if resp.status().is_success() {
                let body: serde_json::Value = resp.json().await?;
                println!("{}", serde_json::to_string_pretty(&body)?);
            } else {
                return Err(anyhow!("Server returned: {}", resp.status()));
            }
        }

        ServerCmd::Capabilities => {
            let sp = output::spinner("Fetching capabilities...");
            let capabilities = client
                .get_capabilities()
                .await
                .context("Failed to fetch capabilities")?;
            sp.finish_and_clear();

            // change_password capability
            output::kv(&[(
                "change_password enabled",
                if capabilities.change_password.enabled {
                    "true"
                } else {
                    "false"
                },
            )]);

            // room versions
            output::kv(&[(
                "default room version",
                capabilities.room_versions.default.as_str(),
            )]);
            println!("Supported room versions:");
            for (ver, stability) in &capabilities.room_versions.available {
                println!("  {} ({:?})", ver, stability);
            }
        }

        ServerCmd::WellKnown { domain } => {
            let sp = output::spinner(&format!("Fetching well-known for {}...", domain));
            let url = format!("https://{}/.well-known/matrix/client", domain);
            let http_client = reqwest::Client::new();
            let resp = http_client
                .get(&url)
                .send()
                .await
                .context("Failed to fetch well-known")?;
            sp.finish_and_clear();

            if resp.status().is_success() {
                let body: serde_json::Value = resp.json().await?;
                println!("{}", serde_json::to_string_pretty(&body)?);
            } else {
                return Err(anyhow!("Well-known not found: HTTP {}", resp.status()));
            }
        }

        ServerCmd::PublicRooms { term, limit, server } => {
            use matrix_sdk::ruma::{
                api::client::directory::get_public_rooms_filtered::v3::Request as FilteredReq,
                UInt,
            };

            let mut req = FilteredReq::new();
            req.limit = Some(UInt::try_from(limit as u64).unwrap_or(UInt::MAX));
            if let Some(ref t) = term {
                req.filter.generic_search_term = Some(t.clone());
            }
            if let Some(ref s) = server {
                req.server = Some(
                    s.as_str()
                        .try_into()
                        .context("Invalid server name")?,
                );
            }

            let sp = output::spinner("Fetching public rooms...");
            let resp = client
                .public_rooms_filtered(req)
                .await
                .context("Failed to fetch public rooms")?;
            sp.finish_and_clear();

            let rows: Vec<Vec<String>> = resp
                .chunk
                .iter()
                .map(|r| {
                    vec![
                        r.room_id.to_string(),
                        r.name.as_deref().unwrap_or("(unnamed)").to_string(),
                        r.num_joined_members.to_string(),
                        r.topic
                            .as_deref()
                            .unwrap_or("")
                            .chars()
                            .take(60)
                            .collect(),
                    ]
                })
                .collect();

            if let Some(total) = resp.total_room_count_estimate {
                output::info(&format!(
                    "Showing {} of ~{} public rooms",
                    rows.len(),
                    total
                ));
            }
            output::table(&["Room ID", "Name", "Members", "Topic"], rows);
        }

        ServerCmd::Turn => {
            use matrix_sdk::ruma::api::client::voip::get_turn_server_info::v3::Request as TurnReq;
            let sp = output::spinner("Fetching TURN servers...");
            let resp = client
                .send(TurnReq::new(), None)
                .await
                .context("Failed to fetch TURN info")?;
            sp.finish_and_clear();

            output::kv(&[
                ("Username", &resp.username),
                ("Password", &resp.password),
                ("TTL", &format!("{}s", resp.ttl.as_secs())),
            ]);
            println!("TURN URIs:");
            for uri in &resp.uris {
                println!("  {}", uri);
            }
        }
    }
    Ok(())
}
