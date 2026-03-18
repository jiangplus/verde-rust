use anyhow::{anyhow, Context, Result};
use clap::Subcommand;
use matrix_sdk::{
    config::SyncSettings,
    room::MessagesOptions,
    ruma::{
        api::Direction,
        events::{
            reaction::ReactionEventContent,
            relation::Annotation,
            room::message::{
                EmoteMessageEventContent, MessageType, RoomMessageEventContent,
                ReplacementMetadata,
            },
            AnyMessageLikeEvent, AnySyncMessageLikeEvent, AnySyncTimelineEvent, AnyTimelineEvent,
        },
        EventId, OwnedEventId, RoomId, UInt,
    },
    sync::SyncResponse,
};

use crate::{output, session::load_session};

#[derive(Debug, Subcommand)]
pub enum MessagesCmd {
    /// Send a text message to a room
    Send {
        room_id: String,
        #[arg(trailing_var_arg = true, required = true)]
        text: Vec<String>,
    },
    /// Send an HTML message to a room
    SendHtml {
        room_id: String,
        #[arg(trailing_var_arg = true, required = true)]
        html: Vec<String>,
        #[arg(long)]
        plain: Option<String>,
    },
    /// Send a notice message to a room
    Notice {
        room_id: String,
        #[arg(trailing_var_arg = true, required = true)]
        text: Vec<String>,
    },
    /// Send an emote message to a room
    Emote {
        room_id: String,
        #[arg(trailing_var_arg = true, required = true)]
        text: Vec<String>,
    },
    /// Reply to a message
    Reply {
        room_id: String,
        event_id: String,
        #[arg(trailing_var_arg = true, required = true)]
        text: Vec<String>,
    },
    /// React to a message with an emoji
    React {
        room_id: String,
        event_id: String,
        key: String,
    },
    /// Edit an existing message
    Edit {
        room_id: String,
        event_id: String,
        #[arg(trailing_var_arg = true, required = true)]
        new_text: Vec<String>,
    },
    /// Redact (delete) a message
    Redact {
        room_id: String,
        event_id: String,
        #[arg(short = 'r', long)]
        reason: Option<String>,
    },
    /// Show the message timeline for a room
    Timeline {
        room_id: String,
        #[arg(short = 'n', long, default_value = "20")]
        limit: u32,
        #[arg(long)]
        all: bool,
    },
    /// Mark a room as read
    Read { room_id: String },
    /// Send a typing notification
    Typing {
        room_id: String,
        #[arg(long)]
        stop: bool,
        #[arg(short = 't', long, default_value = "4000")]
        timeout_ms: u32,
    },
    /// Send a custom room event
    Event {
        room_id: String,
        event_type: String,
        json_content: String,
    },
    /// Send a custom state event
    State {
        room_id: String,
        event_type: String,
        json_content: String,
        #[arg(short = 'k', long, default_value = "")]
        state_key: String,
    },
    /// Get a specific event by ID
    GetEvent {
        room_id: String,
        event_id: String,
    },
    /// Listen for live messages (blocks forever)
    Listen { room_id: String },
}

pub async fn handle(cmd: MessagesCmd) -> Result<()> {
    let session = load_session()?;
    let client = crate::get_client(&session).await?;

    // Sync once so the client knows about the user's rooms before any get_room() call.
    // Capture the response so Timeline can use the freshly-synced events directly.
    // (listen does its own long-running sync; skip it here)
    let sync_resp: Option<SyncResponse> = if !matches!(cmd, MessagesCmd::Listen { .. }) {
        let sp = output::spinner("Syncing...");
        let resp = client.sync_once(SyncSettings::default()).await
            .context("Sync failed")?;
        sp.finish_and_clear();
        Some(resp)
    } else {
        None
    };

    match cmd {
        MessagesCmd::Send { room_id, text } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let msg = text.join(" ");
            let sp = output::spinner("Sending...");
            let resp = room
                .send(RoomMessageEventContent::text_plain(msg))
                .await
                .context("Failed to send message")?;
            sp.finish_and_clear();
            output::success(&format!("Sent: {}", resp.event_id));
        }

        MessagesCmd::SendHtml { room_id, html, plain } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let html_str = html.join(" ");
            let plain_str = plain.unwrap_or_else(|| html_str.clone());
            let sp = output::spinner("Sending...");
            let resp = room
                .send(RoomMessageEventContent::text_html(plain_str, html_str))
                .await
                .context("Failed to send HTML message")?;
            sp.finish_and_clear();
            output::success(&format!("Sent: {}", resp.event_id));
        }

        MessagesCmd::Notice { room_id, text } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let msg = text.join(" ");
            let content = RoomMessageEventContent::notice_plain(msg);
            let sp = output::spinner("Sending notice...");
            let resp = room
                .send(content)
                .await
                .context("Failed to send notice")?;
            sp.finish_and_clear();
            output::success(&format!("Sent notice: {}", resp.event_id));
        }

        MessagesCmd::Emote { room_id, text } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let msg = text.join(" ");
            let content = RoomMessageEventContent::new(MessageType::Emote(
                EmoteMessageEventContent::plain(msg),
            ));
            let sp = output::spinner("Sending emote...");
            let resp = room
                .send(content)
                .await
                .context("Failed to send emote")?;
            sp.finish_and_clear();
            output::success(&format!("Sent emote: {}", resp.event_id));
        }

        MessagesCmd::Reply {
            room_id,
            event_id,
            text,
        } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let eid = EventId::parse(&event_id).context("Invalid event ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let msg = text.join(" ");

            // Fetch the event being replied to
            let timeline_event = room
                .event(&eid, None)
                .await
                .context("Failed to fetch replied-to event")?;

            let original_event = timeline_event
                .raw()
                .deserialize_as::<matrix_sdk::ruma::events::room::message::OriginalRoomMessageEvent>()
                .context("Event is not a room message or cannot be deserialized")?;

            let content = RoomMessageEventContent::text_plain(msg).make_reply_to(
                &original_event,
                matrix_sdk::ruma::events::room::message::ForwardThread::Yes,
                matrix_sdk::ruma::events::room::message::AddMentions::No,
            );

            let sp = output::spinner("Sending reply...");
            let resp = room
                .send(content)
                .await
                .context("Failed to send reply")?;
            sp.finish_and_clear();
            output::success(&format!("Sent reply: {}", resp.event_id));
        }

        MessagesCmd::React {
            room_id,
            event_id,
            key,
        } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let eid = EventId::parse(&event_id).context("Invalid event ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let content = ReactionEventContent::new(Annotation::new(eid.to_owned(), key.clone()));
            let sp = output::spinner("Sending reaction...");
            let resp = room
                .send(content)
                .await
                .context("Failed to send reaction")?;
            sp.finish_and_clear();
            output::success(&format!("Reacted with '{}': {}", key, resp.event_id));
        }

        MessagesCmd::Edit {
            room_id,
            event_id,
            new_text,
        } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let eid = EventId::parse(&event_id).context("Invalid event ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let new_msg = new_text.join(" ");

            let new_content = RoomMessageEventContent::text_plain(new_msg.clone());
            let metadata = ReplacementMetadata::new(eid.to_owned(), None);
            let content = RoomMessageEventContent::text_plain(format!("* {}", new_msg))
                .make_replacement(metadata, None);

            let sp = output::spinner("Editing message...");
            let resp = room
                .send(content)
                .await
                .context("Failed to edit message")?;
            sp.finish_and_clear();
            output::success(&format!("Edited: {}", resp.event_id));
        }

        MessagesCmd::Redact {
            room_id,
            event_id,
            reason,
        } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let eid = EventId::parse(&event_id).context("Invalid event ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let sp = output::spinner("Redacting message...");
            let resp = room
                .redact(&eid, reason.as_deref(), None)
                .await
                .context("Failed to redact message")?;
            sp.finish_and_clear();
            output::success(&format!("Redacted: {}", resp.event_id));
        }

        MessagesCmd::Timeline {
            room_id,
            limit,
            all,
        } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let _ = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;

            // Use events delivered in the latest sync batch — these are the
            // most-recent messages, which is what users expect from `timeline`.
            let sync_events: Vec<_> = sync_resp
                .as_ref()
                .and_then(|sr| sr.rooms.join.get(&rid))
                .map(|r| {
                    r.timeline
                        .events
                        .iter()
                        .rev()
                        .take(limit as usize)
                        .rev()
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            if sync_events.is_empty() {
                output::info("No messages in the latest sync for this room.");
            } else {
                for sync_event in &sync_events {
                    if let Ok(ev) = sync_event.raw().deserialize() {
                        if let AnySyncTimelineEvent::MessageLike(
                            AnySyncMessageLikeEvent::RoomMessage(msg),
                        ) = ev
                        {
                            if let Some(original) = msg.as_original() {
                                let sender = msg.sender().to_string();
                                let ts = original.origin_server_ts.get();
                                let dt = chrono::DateTime::from_timestamp_millis(i64::from(ts))
                                    .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string())
                                    .unwrap_or_else(|| ts.to_string());
                                let event_id_str = msg.event_id().to_string();
                                match &original.content.msgtype {
                                    MessageType::Text(t) => {
                                        if all {
                                            println!("[{}] {} <{}> {}", dt, event_id_str, sender, t.body);
                                        } else {
                                            println!("[{}] <{}> {}", dt, sender, t.body);
                                        }
                                    }
                                    MessageType::Notice(n) => {
                                        if all {
                                            println!("[{}] {} [{}] {}", dt, event_id_str, sender, n.body);
                                        } else {
                                            println!("[{}] [{}] {}", dt, sender, n.body);
                                        }
                                    }
                                    MessageType::Emote(e) => {
                                        println!("[{}] * {} {}", dt, sender, e.body);
                                    }
                                    MessageType::Image(i) => {
                                        println!("[{}] <{}> [image: {}]", dt, sender, i.body);
                                    }
                                    MessageType::File(f) => {
                                        println!("[{}] <{}> [file: {}]", dt, sender, f.body);
                                    }
                                    _ => {
                                        if all {
                                            println!("[{}] {} <{}> [{}]", dt, event_id_str, sender, original.content.msgtype());
                                        } else {
                                            println!("[{}] <{}> [{}]", dt, sender, original.content.msgtype());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        MessagesCmd::Read { room_id } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;

            let mut opts = MessagesOptions::backward();
            opts.limit = UInt::new(1).unwrap();
            let resp = room.messages(opts).await.context("Failed to fetch events")?;

            if let Some(timeline_event) = resp.chunk.first() {
                if let Some(event_id) = timeline_event.raw().deserialize_as::<AnyTimelineEvent>()
                    .ok()
                    .map(|ev| ev.event_id().to_owned())
                {
                    room.send_single_receipt(
                        matrix_sdk::ruma::api::client::receipt::create_receipt::v3::ReceiptType::Read,
                        matrix_sdk::ruma::events::receipt::ReceiptThread::Unthreaded,
                        event_id.clone(),
                    )
                    .await
                    .context("Failed to mark as read")?;
                    output::success(&format!(
                        "Marked {} as read (up to {})",
                        room_id, event_id
                    ));
                }
            } else {
                output::info("No events to mark as read.");
            }
        }

        MessagesCmd::Typing {
            room_id,
            stop,
            timeout_ms,
        } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            if stop {
                room.typing_notice(false)
                    .await
                    .context("Failed to send typing stop")?;
                output::success("Stopped typing notification.");
            } else {
                room.typing_notice(true)
                    .await
                    .context("Failed to send typing")?;
                output::success(&format!("Sent typing notification ({}ms).", timeout_ms));
            }
        }

        MessagesCmd::Event {
            room_id,
            event_type,
            json_content,
        } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let _ = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;

            let content: serde_json::Value =
                serde_json::from_str(&json_content).context("Invalid JSON content")?;
            let sp = output::spinner("Sending event...");

            // Generate a transaction ID
            let txn_id = format!("{}", uuid_v4());

            let url = format!(
                "{}/_matrix/client/v3/rooms/{}/send/{}/{}",
                session.homeserver_url,
                rid.as_str(),
                event_type,
                txn_id
            );

            let http_client = reqwest::Client::new();
            let resp = http_client
                .put(&url)
                .bearer_auth(&session.access_token)
                .json(&content)
                .send()
                .await
                .context("Failed to send event")?;

            sp.finish_and_clear();
            if resp.status().is_success() {
                let body: serde_json::Value = resp.json().await?;
                output::success(&format!(
                    "Sent event: {}",
                    body.get("event_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("(no event_id)")
                ));
            } else {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("Server returned {}: {}", status, body));
            }
        }

        MessagesCmd::State {
            room_id,
            event_type,
            json_content,
            state_key,
        } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let _ = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;

            let content: serde_json::Value =
                serde_json::from_str(&json_content).context("Invalid JSON content")?;
            let sp = output::spinner("Sending state event...");

            let url = format!(
                "{}/_matrix/client/v3/rooms/{}/state/{}/{}",
                session.homeserver_url,
                rid.as_str(),
                event_type,
                state_key
            );

            let http_client = reqwest::Client::new();
            let resp = http_client
                .put(&url)
                .bearer_auth(&session.access_token)
                .json(&content)
                .send()
                .await
                .context("Failed to send state event")?;

            sp.finish_and_clear();
            if resp.status().is_success() {
                let body: serde_json::Value = resp.json().await?;
                output::success(&format!(
                    "Sent state event: {}",
                    body.get("event_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("(no event_id)")
                ));
            } else {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("Server returned {}: {}", status, body));
            }
        }

        MessagesCmd::GetEvent { room_id, event_id } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;
            let eid = EventId::parse(&event_id).context("Invalid event ID")?;
            let room = client.get_room(&rid).ok_or_else(|| anyhow!("Room not found"))?;
            let sp = output::spinner("Fetching event...");
            let ev = room
                .event(&eid, None)
                .await
                .context("Failed to fetch event")?;
            sp.finish_and_clear();
            let json = serde_json::to_string_pretty(ev.raw())?;
            println!("{}", json);
        }

        MessagesCmd::Listen { room_id } => {
            let rid = RoomId::parse(&room_id).context("Invalid room ID")?;

            output::info(&format!("Listening for messages in {}...", room_id));
            output::info("Press Ctrl+C to stop.");

            client.add_event_handler(
                move |ev: matrix_sdk::ruma::events::room::message::OriginalSyncRoomMessageEvent,
                      room: matrix_sdk::room::Room| {
                    let rid_clone = rid.clone();
                    async move {
                        if room.room_id() != rid_clone.as_ref() as &matrix_sdk::ruma::RoomId {
                            return;
                        }
                        let sender = ev.sender.to_string();
                        use matrix_sdk::ruma::events::room::message::MessageType;
                        match &ev.content.msgtype {
                            MessageType::Text(t) => println!("<{}> {}", sender, t.body),
                            MessageType::Notice(n) => println!("[{}] {}", sender, n.body),
                            MessageType::Emote(e) => println!("* {} {}", sender, e.body),
                            MessageType::Image(i) => {
                                println!("<{}> [image: {}]", sender, i.body)
                            }
                            MessageType::File(f) => {
                                println!("<{}> [file: {}]", sender, f.body)
                            }
                            _ => println!("<{}> [{}]", sender, ev.content.msgtype()),
                        }
                    }
                },
            );

            client
                .sync(SyncSettings::default())
                .await
                .context("Sync failed")?;
        }
    }
    Ok(())
}

/// Generate a simple pseudo-random transaction ID using timestamps
fn uuid_v4() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{:016x}{:08x}", secs, ns)
}
