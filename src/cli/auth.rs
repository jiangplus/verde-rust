use anyhow::{anyhow, Context, Result};
use clap::Subcommand;
use matrix_sdk::{
    ruma::api::client::session::get_login_types::v3::LoginType,
    Client,
};

use crate::{
    output,
    session::{delete_session, load_session, save_session, Session},
};

#[derive(Debug, Subcommand)]
pub enum AuthCmd {
    /// Login to a Matrix homeserver
    Login {
        #[arg(short = 's', long)]
        server: String,
        #[arg(short = 'u', long)]
        user_id: String,
        #[arg(short = 'p', long)]
        password: String,
        #[arg(short = 'd', long)]
        device_name: Option<String>,
    },
    /// Register a new account
    Register {
        #[arg(short = 's', long)]
        server: String,
        #[arg(short = 'u', long)]
        username: String,
        #[arg(short = 'p', long)]
        password: String,
    },
    /// Logout from the current session
    Logout,
    /// Show who you are logged in as
    Whoami,
    /// List available login flows for a homeserver
    Flows {
        #[arg(short = 's', long)]
        server: String,
    },
    /// Discover homeserver from a domain using well-known
    Discover { domain: String },
}

pub async fn handle(cmd: AuthCmd) -> Result<()> {
    match cmd {
        AuthCmd::Login {
            server,
            user_id,
            password,
            device_name,
        } => {
            let sp = output::spinner("Logging in...");
            let client = Client::builder()
                .homeserver_url(&server)
                .build()
                .await
                .context("Failed to build client")?;

            let device_display_name = device_name.as_deref().unwrap_or("verde-cli");

            let login_builder = client
                .matrix_auth()
                .login_username(&user_id, &password)
                .initial_device_display_name(device_display_name);

            let login_response = login_builder.send().await.context("Login failed")?;

            let session = Session {
                homeserver_url: server.clone(),
                user_id: login_response.user_id.to_string(),
                access_token: login_response.access_token.clone(),
                device_id: login_response.device_id.to_string(),
            };
            save_session(&session)?;
            sp.finish_and_clear();
            output::success(&format!("Logged in as {}", session.user_id));
        }

        AuthCmd::Register {
            server,
            username,
            password,
        } => {
            let sp = output::spinner("Registering...");
            let client = Client::builder()
                .homeserver_url(&server)
                .build()
                .await
                .context("Failed to build client")?;

            use matrix_sdk::ruma::api::client::account::register::v3::Request as RegisterRequest;

            let mut req = RegisterRequest::new();
            req.username = Some(username.clone());
            req.password = Some(password.clone());

            match client.matrix_auth().register(req).await {
                Ok(resp) => {
                    sp.finish_and_clear();
                    output::success(&format!("Registered as {}", resp.user_id));
                    if let (Some(token), Some(device_id)) = (resp.access_token, resp.device_id) {
                        let session = Session {
                            homeserver_url: server,
                            user_id: resp.user_id.to_string(),
                            access_token: token,
                            device_id: device_id.to_string(),
                        };
                        save_session(&session)?;
                        output::info("Session saved.");
                    } else {
                        output::info("Registration succeeded but no access token returned (may need email verification).");
                    }
                }
                Err(e) => {
                    sp.finish_and_clear();
                    return Err(anyhow!("Registration failed: {}", e));
                }
            }
        }

        AuthCmd::Logout => {
            let session = load_session()?;
            let sp = output::spinner("Logging out...");
            let client = crate::get_client(&session).await?;
            client
                .matrix_auth()
                .logout()
                .await
                .context("Logout request failed")?;
            delete_session()?;
            sp.finish_and_clear();
            output::success("Logged out successfully.");
        }

        AuthCmd::Whoami => {
            let session = load_session()?;
            let client = crate::get_client(&session).await?;
            let whoami = client.whoami().await.context("whoami request failed")?;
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

        AuthCmd::Flows { server } => {
            let client = Client::builder()
                .homeserver_url(&server)
                .build()
                .await
                .context("Failed to build client")?;
            let login_types = client
                .matrix_auth()
                .get_login_types()
                .await
                .context("Failed to fetch login types")?;
            println!("Available login flows for {}:", server);
            for flow in &login_types.flows {
                match flow {
                    LoginType::Password(_) => println!("  - m.login.password"),
                    LoginType::Sso(sso) => {
                        print!("  - m.login.sso");
                        if !sso.identity_providers.is_empty() {
                            print!(" (providers: ");
                            let providers: Vec<_> =
                                sso.identity_providers.iter().map(|p| p.name.as_str()).collect();
                            print!("{}", providers.join(", "));
                            print!(")");
                        }
                        println!();
                    }
                    LoginType::Token(_) => println!("  - m.login.token"),
                    _ => println!("  - (unknown flow)"),
                }
            }
        }

        AuthCmd::Discover { domain } => {
            let sp = output::spinner(&format!("Discovering homeserver for {}...", domain));
            let url = format!("https://{}/.well-known/matrix/client", domain);
            let resp = reqwest::get(&url).await.context("Failed to fetch well-known")?;
            sp.finish_and_clear();
            if resp.status().is_success() {
                let json: serde_json::Value =
                    resp.json().await.context("Failed to parse well-known response")?;
                if let Some(homeserver) = json
                    .get("m.homeserver")
                    .and_then(|v| v.get("base_url"))
                    .and_then(|v| v.as_str())
                {
                    output::kv(&[("Homeserver", homeserver)]);
                    if let Some(identity) = json
                        .get("m.identity_server")
                        .and_then(|v| v.get("base_url"))
                        .and_then(|v| v.as_str())
                    {
                        output::kv(&[("Identity Server", identity)]);
                    }
                } else {
                    output::info("Well-known found but no m.homeserver entry.");
                    println!("{}", serde_json::to_string_pretty(&json)?);
                }
            } else {
                return Err(anyhow!(
                    "Well-known not found for domain {} (HTTP {})",
                    domain,
                    resp.status()
                ));
            }
        }
    }
    Ok(())
}
