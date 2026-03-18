use anyhow::{anyhow, Context, Result};
use clap::Subcommand;
use matrix_sdk::ruma::api::client::push::{
    delete_pushrule::v3::Request as DeletePushRuleReq,
    set_pushrule_enabled::v3::Request as SetEnabledReq,
    RuleKind,
};

use crate::{output, session::load_session};

#[derive(Debug, Subcommand)]
pub enum PushCmd {
    /// List all push rules
    List,
    /// Enable a push rule
    Enable { rule_id: String },
    /// Disable a push rule
    Disable { rule_id: String },
    /// Delete a push rule
    Delete { rule_id: String },
    /// Add a content push rule
    AddContent {
        rule_id: String,
        pattern: String,
        #[arg(short = 'a', long)]
        actions_json: Option<String>,
    },
    /// List pushers
    Pushers,
}

pub async fn handle(cmd: PushCmd) -> Result<()> {
    let session = load_session()?;
    let client = crate::get_client(&session).await?;

    match cmd {
        PushCmd::List => {
            let sp = output::spinner("Fetching push rules...");
            let push_rules = client
                .account()
                .push_rules()
                .await
                .context("Failed to fetch push rules")?;
            sp.finish_and_clear();

            println!("=== Override Rules ===");
            for rule in &push_rules.override_ {
                let enabled = if rule.enabled { "enabled" } else { "disabled" };
                println!(
                    "  [{}] {} ({} conditions)",
                    enabled,
                    rule.rule_id,
                    rule.conditions.len()
                );
            }
            println!("\n=== Content Rules ===");
            for rule in &push_rules.content {
                let enabled = if rule.enabled { "enabled" } else { "disabled" };
                println!(
                    "  [{}] {} (pattern: {})",
                    enabled, rule.rule_id, rule.pattern
                );
            }
            println!("\n=== Room Rules ===");
            for rule in &push_rules.room {
                let enabled = if rule.enabled { "enabled" } else { "disabled" };
                println!("  [{}] {}", enabled, rule.rule_id);
            }
            println!("\n=== Sender Rules ===");
            for rule in &push_rules.sender {
                let enabled = if rule.enabled { "enabled" } else { "disabled" };
                println!("  [{}] {}", enabled, rule.rule_id);
            }
            println!("\n=== Underride Rules ===");
            for rule in &push_rules.underride {
                let enabled = if rule.enabled { "enabled" } else { "disabled" };
                println!(
                    "  [{}] {} ({} conditions)",
                    enabled,
                    rule.rule_id,
                    rule.conditions.len()
                );
            }
        }

        PushCmd::Enable { rule_id } => {
            let kind = infer_rule_kind(&rule_id);
            let req = SetEnabledReq::new(kind, rule_id.clone(), true);
            let sp = output::spinner(&format!("Enabling rule {}...", rule_id));
            client
                .send(req, None)
                .await
                .context("Failed to enable push rule")?;
            sp.finish_and_clear();
            output::success(&format!("Enabled push rule: {}", rule_id));
        }

        PushCmd::Disable { rule_id } => {
            let kind = infer_rule_kind(&rule_id);
            let req = SetEnabledReq::new(kind, rule_id.clone(), false);
            let sp = output::spinner(&format!("Disabling rule {}...", rule_id));
            client
                .send(req, None)
                .await
                .context("Failed to disable push rule")?;
            sp.finish_and_clear();
            output::success(&format!("Disabled push rule: {}", rule_id));
        }

        PushCmd::Delete { rule_id } => {
            let kind = infer_rule_kind(&rule_id);
            let req = DeletePushRuleReq::new(kind, rule_id.clone());
            let sp = output::spinner(&format!("Deleting rule {}...", rule_id));
            client
                .send(req, None)
                .await
                .context("Failed to delete push rule")?;
            sp.finish_and_clear();
            output::success(&format!("Deleted push rule: {}", rule_id));
        }

        PushCmd::AddContent {
            rule_id,
            pattern,
            actions_json,
        } => {
            use matrix_sdk::ruma::push::Action;

            let actions: Vec<serde_json::Value> = if let Some(json) = actions_json {
                serde_json::from_str(&json).context("Invalid actions JSON")?
            } else {
                vec![serde_json::json!("notify")]
            };

            let url = format!(
                "{}/_matrix/client/v3/pushrules/global/content/{}",
                session.homeserver_url, rule_id
            );

            let body = serde_json::json!({
                "pattern": pattern,
                "actions": actions,
            });

            let sp = output::spinner(&format!("Adding content rule {}...", rule_id));
            let http_client = reqwest::Client::new();
            let resp = http_client
                .put(&url)
                .bearer_auth(&session.access_token)
                .json(&body)
                .send()
                .await
                .context("Failed to add content push rule")?;
            sp.finish_and_clear();

            if resp.status().is_success() {
                output::success(&format!(
                    "Added content push rule: {} (pattern: {})",
                    rule_id, pattern
                ));
            } else {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(anyhow!("Server returned {}: {}", status, body));
            }
        }

        PushCmd::Pushers => {
            use matrix_sdk::ruma::api::client::push::get_pushers::v3::Request as GetPushersReq;
            let sp = output::spinner("Fetching pushers...");
            let resp = client
                .send(GetPushersReq::new(), None)
                .await
                .context("Failed to fetch pushers")?;
            sp.finish_and_clear();

            if resp.pushers.is_empty() {
                output::info("No pushers configured.");
            } else {
                let rows: Vec<Vec<String>> = resp
                    .pushers
                    .iter()
                    .map(|p| {
                        let kind_str = match &p.kind {
                            matrix_sdk::ruma::api::client::push::PusherKind::Http(_) => {
                                "http".to_string()
                            }
                            matrix_sdk::ruma::api::client::push::PusherKind::Email(_) => {
                                "email".to_string()
                            }
                            _ => "unknown".to_string(),
                        };
                        vec![
                            p.ids.pushkey.to_string(),
                            kind_str,
                            p.ids.app_id.to_string(),
                            p.app_display_name.to_string(),
                            p.device_display_name.to_string(),
                            p.lang.to_string(),
                        ]
                    })
                    .collect();
                output::table(
                    &["Push Key", "Kind", "App ID", "App Name", "Device Name", "Lang"],
                    rows,
                );
            }
        }
    }
    Ok(())
}

/// Infer rule kind from rule_id pattern.
fn infer_rule_kind(rule_id: &str) -> RuleKind {
    if rule_id.starts_with(".m.rule.call")
        || rule_id.starts_with(".m.rule.room_one_to_one")
        || rule_id.starts_with(".m.rule.message")
        || rule_id.starts_with(".m.rule.encrypted")
    {
        RuleKind::Underride
    } else if rule_id.starts_with(".m.rule.") {
        RuleKind::Override
    } else if rule_id.starts_with('!') {
        RuleKind::Room
    } else if rule_id.starts_with('@') {
        RuleKind::Sender
    } else {
        RuleKind::Content
    }
}
