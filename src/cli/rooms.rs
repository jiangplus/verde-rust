use anyhow::{anyhow, Context, Result};
use clap::Subcommand;
use matrix_sdk::{
    config::SyncSettings,
    ruma::{
        api::client::{
            room::{
                aliases::v3::Request as AliasesReq,
                create_room::v3::{Request as CreateRoomRequest, RoomPreset},
                upgrade_room::v3::Request as UpgradeRoomReq,
            },
        },
        events::{
            room::power_levels::RoomPowerLevelsEventContent,
        },
        OwnedUserId, RoomId, RoomVersionId, UserId,
    },

};

use crate::{output, session::load_session};

#[derive(Debug, Subcommand)]
pub enum RoomsCmd {
    /// List joined rooms (optionally include invites)
    List {
        #[arg(long)]
        invites: bool,
    },
    /// Create a new room
    Create {
        #[arg(short = 'n', long)]
        name: Option<String>,
        #[arg(short = 't', long)]
        topic: Option<String>,
        #[arg(long)]
        public: bool,
        #[arg(long, value_name = "userId")]
        invite: Vec<String>,
    },
    /// Join a room by ID or alias
    Join { room_id_or_alias: String },
    /// Leave a room
    Leave { room_id: String },
    /// Get information about a room
    Info { room_id: String },
    /// List members of a room
    Members { room_id: String },
    /// Invite a user to a room
    Invite {
        room_id: String,
        user_id: String,
    },
    /// Kick a user from a room
    Kick {
        room_id: String,
        user_id: String,
        #[arg(short = 'r', long)]
        reason: Option<String>,
    },
    /// Ban a user from a room
    Ban {
        room_id: String,
        user_id: String,
        #[arg(short = 'r', long)]
        reason: Option<String>,
    },
    /// Unban a user from a room
    Unban {
        room_id: String,
        user_id: String,
    },
    /// Set the name of a room
    SetName {
        room_id: String,
        name: String,
    },
    /// Set the topic of a room
    SetTopic {
        room_id: String,
        topic: String,
    },
    /// Resolve a room alias to a room ID
    Resolve { alias: String },
    /// Search the public room directory
    Search {
        term: String,
        #[arg(short = 'l', long, default_value = "10")]
        limit: u32,
        #[arg(short = 's', long)]
        server: Option<String>,
    },
    /// List aliases for a room
    Aliases { room_id: String },
    /// Upgrade a room to a new version
    Upgrade {
        room_id: String,
        version: String,
    },
    /// Set power level for a user in a room
    PowerLevel {
        room_id: String,
        user_id: String,
        level: i64,
    },
    /// Fetch scrollback (message history) for a room
    Scrollback {
        room_id: String,
        #[arg(short = 'n', long, default_value = "20")]
        limit: u32,
    },
}

pub async fn handle(cmd: RoomsCmd) -> Result<()> {
    let session = load_session()?;
    let client = crate::get_client(&session).await?;

    match cmd {
        RoomsCmd::List { invites } => {
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();

            let joined = client.joined_rooms();
            let mut rows: Vec<Vec<String>> = joined
                .iter()
                .map(|r| {
                    vec![
                        r.room_id().to_string(),
                        r.cached_display_name()
                            .map(|n| n.to_string())
                            .unwrap_or_else(|| r.name().unwrap_or_default()),
                        "joined".to_string(),
                    ]
                })
                .collect();

            if invites {
                let invited = client.invited_rooms();
                for r in &invited {
                    rows.push(vec![
                        r.room_id().to_string(),
                        r.cached_display_name()
                            .map(|n| n.to_string())
                            .unwrap_or_else(|| r.name().unwrap_or_default()),
                        "invited".to_string(),
                    ]);
                }
            }

            output::table(&["Room ID", "Name", "State"], rows);
        }

        RoomsCmd::Create {
            name,
            topic,
            public,
            invite,
        } => {
            let mut req = CreateRoomRequest::new();
            req.name = name.clone();
            req.topic = topic.clone();
            if public {
                req.preset = Some(RoomPreset::PublicChat);
            }

            let user_ids: Vec<OwnedUserId> = invite
                .iter()
                .filter_map(|uid| UserId::parse(uid).ok())
                .collect();
            req.invite = user_ids;

            let sp = output::spinner("Creating room...");
            let room = client.create_room(req).await.context("Failed to create room")?;
            sp.finish_and_clear();
            output::success(&format!("Created room: {}", room.room_id()));
        }

        RoomsCmd::Join { room_id_or_alias } => {
            use matrix_sdk::ruma::RoomOrAliasId;
            let sp = output::spinner(&format!("Joining {}...", room_id_or_alias));
            let alias = expand_alias(&room_id_or_alias, &session.homeserver_url);
            let id_or_alias = <&RoomOrAliasId>::try_from(alias.as_str())
                .with_context(|| format!("Invalid room ID or alias: {}", alias))?;
            client
                .join_room_by_id_or_alias(id_or_alias, &[])
                .await
                .context("Failed to join room")?;
            sp.finish_and_clear();
            output::success(&format!("Joined {}", room_id_or_alias));
        }

        RoomsCmd::Leave { room_id } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();
            let room = client
                .get_room(&rid)
                .ok_or_else(|| anyhow!("Room not found (not joined?)"))?;
            let sp = output::spinner("Leaving room...");
            room.leave().await.context("Failed to leave room")?;
            sp.finish_and_clear();
            output::success(&format!("Left {}", room_id));
        }

        RoomsCmd::Info { room_id } => {
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();

            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;

            use matrix_sdk::RoomState;
            let state = match room.state() {
                RoomState::Joined => "joined",
                RoomState::Left => "left",
                RoomState::Invited => "invited",
                _ => "unknown",
            };

            let display_name = room
                .cached_display_name()
                .map(|n| n.to_string())
                .unwrap_or_else(|| room.name().unwrap_or_default());

            output::kv(&[
                ("Room ID", room.room_id().as_str()),
                ("Name", &display_name),
                ("State", state),
                ("Topic", room.topic().as_deref().unwrap_or("(none)")),
                ("Members", &room.joined_members_count().to_string()),
                (
                    "Avatar",
                    room.avatar_url()
                        .map(|u| u.to_string())
                        .as_deref()
                        .unwrap_or("(none)"),
                ),
                (
                    "Canonical Alias",
                    room.canonical_alias()
                        .map(|a| a.to_string())
                        .as_deref()
                        .unwrap_or("(none)"),
                ),
            ]);
        }

        RoomsCmd::Members { room_id } => {
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();

            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;

            let sp = output::spinner("Fetching members...");
            let members = room
                .members(matrix_sdk::RoomMemberships::JOIN)
                .await
                .context("Failed to fetch members")?;
            sp.finish_and_clear();

            let rows: Vec<Vec<String>> = members
                .iter()
                .map(|m| {
                    vec![
                        m.user_id().to_string(),
                        m.display_name().unwrap_or("(no name)").to_string(),
                        m.membership().to_string(),
                    ]
                })
                .collect();
            output::table(&["User ID", "Display Name", "Membership"], rows);
        }

        RoomsCmd::Invite { room_id, user_id } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let uid = UserId::parse(&user_id)
                .with_context(|| format!("Invalid user ID: {}", user_id))?;
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let sp = output::spinner(&format!("Inviting {}...", user_id));
            room.invite_user_by_id(&uid)
                .await
                .context("Failed to invite user")?;
            sp.finish_and_clear();
            output::success(&format!("Invited {} to {}", user_id, room_id));
        }

        RoomsCmd::Kick {
            room_id,
            user_id,
            reason,
        } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let uid = UserId::parse(&user_id)
                .with_context(|| format!("Invalid user ID: {}", user_id))?;
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let sp = output::spinner(&format!("Kicking {}...", user_id));
            room.kick_user(&uid, reason.as_deref())
                .await
                .context("Failed to kick user")?;
            sp.finish_and_clear();
            output::success(&format!("Kicked {} from {}", user_id, room_id));
        }

        RoomsCmd::Ban {
            room_id,
            user_id,
            reason,
        } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let uid = UserId::parse(&user_id)
                .with_context(|| format!("Invalid user ID: {}", user_id))?;
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let sp = output::spinner(&format!("Banning {}...", user_id));
            room.ban_user(&uid, reason.as_deref())
                .await
                .context("Failed to ban user")?;
            sp.finish_and_clear();
            output::success(&format!("Banned {} from {}", user_id, room_id));
        }

        RoomsCmd::Unban { room_id, user_id } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let uid = UserId::parse(&user_id)
                .with_context(|| format!("Invalid user ID: {}", user_id))?;
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let sp = output::spinner(&format!("Unbanning {}...", user_id));
            room.unban_user(&uid, None)
                .await
                .context("Failed to unban user")?;
            sp.finish_and_clear();
            output::success(&format!("Unbanned {} from {}", user_id, room_id));
        }

        RoomsCmd::SetName { room_id, name } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let sp = output::spinner("Setting room name...");
            room.set_name(name.clone())
                .await
                .context("Failed to set room name")?;
            sp.finish_and_clear();
            output::success(&format!("Room name set to '{}'", name));
        }

        RoomsCmd::SetTopic { room_id, topic } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let sp = output::spinner("Setting room topic...");
            room.set_room_topic(&topic)
                .await
                .context("Failed to set room topic")?;
            sp.finish_and_clear();
            output::success(&format!("Room topic set to '{}'", topic));
        }

        RoomsCmd::Resolve { alias } => {
            use matrix_sdk::ruma::RoomAliasId;
            let alias_id = RoomAliasId::parse(&alias)
                .with_context(|| format!("Invalid room alias: {}", alias))?;
            let sp = output::spinner("Resolving alias...");
            let resp = client
                .resolve_room_alias(&alias_id)
                .await
                .context("Failed to resolve alias")?;
            sp.finish_and_clear();
            output::kv(&[
                ("Room ID", resp.room_id.as_str()),
                (
                    "Servers",
                    &resp
                        .servers
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            ]);
        }

        RoomsCmd::Search { term, limit, server } => {
            use matrix_sdk::ruma::{
                api::client::directory::get_public_rooms_filtered::v3::Request as FilteredReq,
                UInt,
            };

            let mut req = FilteredReq::new();
            req.limit = Some(UInt::try_from(limit as u64).unwrap_or(UInt::MAX));
            req.filter.generic_search_term = Some(term.clone());
            if let Some(ref s) = server {
                req.server = Some(
                    s.as_str()
                        .try_into()
                        .context("Invalid server name")?,
                );
            }

            let sp = output::spinner("Searching rooms...");
            let resp = client
                .public_rooms_filtered(req)
                .await
                .context("Failed to search rooms")?;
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
            output::table(&["Room ID", "Name", "Members", "Topic"], rows);
        }

        RoomsCmd::Aliases { room_id } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let sp = output::spinner("Fetching aliases...");
            let req = AliasesReq::new(rid);
            let resp = client.send(req, None).await.context("Failed to fetch aliases")?;
            sp.finish_and_clear();
            if resp.aliases.is_empty() {
                output::info("No aliases found.");
            } else {
                for alias in &resp.aliases {
                    println!("{}", alias);
                }
            }
        }

        RoomsCmd::Upgrade { room_id, version } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let ver: RoomVersionId = version
                .as_str()
                .try_into()
                .with_context(|| format!("Invalid room version: {}", version))?;
            let req = UpgradeRoomReq::new(rid, ver);
            let sp = output::spinner(&format!("Upgrading room to version {}...", version));
            let resp = client
                .send(req, None)
                .await
                .context("Failed to upgrade room")?;
            sp.finish_and_clear();
            output::success(&format!(
                "Room upgraded. New room ID: {}",
                resp.replacement_room
            ));
        }

        RoomsCmd::PowerLevel {
            room_id,
            user_id,
            level,
        } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let uid = UserId::parse(&user_id)
                .with_context(|| format!("Invalid user ID: {}", user_id))?;
            let sp = output::spinner("Syncing...");
            client.sync_once(SyncSettings::default()).await?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;

            let power_levels_event = room
                .get_state_event_static::<RoomPowerLevelsEventContent>()
                .await
                .context("Failed to get power levels")?
                .ok_or_else(|| anyhow!("No power levels event found"))?;

            let mut power_levels = power_levels_event
                .deserialize()
                .context("Failed to deserialize power levels")?
                .original_content()
                .ok_or_else(|| anyhow!("No original content in power levels event"))?
                .clone();

            use matrix_sdk::ruma::Int;
            let int_level = Int::try_from(level).context("Power level out of range")?;
            power_levels.users.insert(uid.to_owned(), int_level);

            let sp = output::spinner("Setting power level...");
            room.send_state_event(power_levels)
                .await
                .context("Failed to set power level")?;
            sp.finish_and_clear();
            output::success(&format!(
                "Set power level of {} to {} in {}",
                user_id, level, room_id
            ));
        }

        RoomsCmd::Scrollback { room_id, limit } => {
            let rid = RoomId::parse(&room_id)
                .with_context(|| format!("Invalid room ID: {}", room_id))?;
            let sp = output::spinner("Syncing...");
            let sync_resp = client.sync_once(SyncSettings::default()).await
                .context("Sync failed")?;
            sp.finish_and_clear();
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;

            let sp = output::spinner("Fetching message history...");

            use matrix_sdk::{
                room::MessagesOptions,
                ruma::{api::Direction, UInt},
            };

            // Use the prev_batch token from the sync so we paginate correctly
            // backwards from the start of the current sync window.
            let prev_batch = sync_resp
                .rooms
                .join
                .get(&rid)
                .and_then(|r| r.timeline.prev_batch.clone());

            let mut opts = MessagesOptions::backward();
            opts.limit = UInt::try_from(limit as u64).unwrap_or(UInt::MAX);
            if let Some(token) = prev_batch {
                opts.from = Some(token);
            }

            let resp = room.messages(opts).await.context("Failed to fetch messages")?;
            sp.finish_and_clear();

            for timeline_event in resp.chunk.iter().rev() {
                if let Ok(ev) = timeline_event
                    .raw()
                    .deserialize_as::<matrix_sdk::ruma::events::AnyTimelineEvent>()
                {
                    use matrix_sdk::ruma::events::{AnyMessageLikeEvent, AnyTimelineEvent};
                    if let AnyTimelineEvent::MessageLike(AnyMessageLikeEvent::RoomMessage(msg)) = ev {
                        if let Some(original) = msg.as_original() {
                            let sender = msg.sender().to_string();
                            use matrix_sdk::ruma::events::room::message::MessageType;
                            match &original.content.msgtype {
                                MessageType::Text(t) => println!("<{}> {}", sender, t.body),
                                MessageType::Notice(n) => println!("[{}] {}", sender, n.body),
                                MessageType::Emote(e) => println!("* {} {}", sender, e.body),
                                MessageType::Image(i) => {
                                    println!("<{}> [image: {}]", sender, i.body)
                                }
                                MessageType::File(f) => {
                                    println!("<{}> [file: {}]", sender, f.body)
                                }
                                _ => println!("<{}> [{}]", sender, original.content.msgtype()),
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn expand_alias(input: &str, homeserver_url: &str) -> String {
    if input.starts_with('#') && !input.contains(':') {
        if let Ok(url) = reqwest::Url::parse(homeserver_url) {
            if let Some(host) = url.host_str() {
                return format!("{}:{}", input, host);
            }
        }
    }
    input.to_string()
}
