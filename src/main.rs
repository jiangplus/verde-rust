mod cli;
mod output;
mod session;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use matrix_sdk::{
    matrix_auth::{MatrixSession, MatrixSessionTokens},
    Client, SessionMeta,
};
use session::Session;

use cli::{
    auth::AuthCmd,
    media::MediaCmd,
    messages::MessagesCmd,
    push::PushCmd,
    rooms::RoomsCmd,
    server::ServerCmd,
    users::UsersCmd,
};

/// verde - A full-featured Matrix protocol CLI client
#[derive(Debug, Parser)]
#[clap(name = "verde", version, about)]
struct Cli {
    #[clap(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Authentication commands
    #[clap(subcommand)]
    Auth(AuthCmd),
    /// Room management commands
    #[clap(subcommand)]
    Rooms(RoomsCmd),
    /// Message commands
    #[clap(subcommand)]
    Messages(MessagesCmd),
    /// User commands
    #[clap(subcommand)]
    Users(UsersCmd),
    /// Media commands
    #[clap(subcommand)]
    Media(MediaCmd),
    /// Server commands
    #[clap(subcommand)]
    Server(ServerCmd),
    /// Push notification commands
    #[clap(subcommand)]
    Push(PushCmd),
}

/// Build a Matrix SDK client from a saved session
pub async fn get_client(session: &Session) -> Result<Client> {
    use matrix_sdk::ruma::{DeviceId, UserId};

    let client = Client::builder()
        .homeserver_url(&session.homeserver_url)
        .build()
        .await
        .context("Failed to build Matrix client")?;

    let user_id = UserId::parse(&session.user_id)
        .with_context(|| format!("Invalid user ID in session: {}", session.user_id))?;

    let device_id: &DeviceId = session.device_id.as_str().into();

    client
        .restore_session(MatrixSession {
            meta: SessionMeta {
                user_id,
                device_id: device_id.to_owned(),
            },
            tokens: MatrixSessionTokens {
                access_token: session.access_token.clone(),
                refresh_token: None,
            },
        })
        .await
        .context("Failed to restore Matrix session")?;

    Ok(client)
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Command::Auth(cmd) => cli::auth::handle(cmd).await,
        Command::Rooms(cmd) => cli::rooms::handle(cmd).await,
        Command::Messages(cmd) => cli::messages::handle(cmd).await,
        Command::Users(cmd) => cli::users::handle(cmd).await,
        Command::Media(cmd) => cli::media::handle(cmd).await,
        Command::Server(cmd) => cli::server::handle(cmd).await,
        Command::Push(cmd) => cli::push::handle(cmd).await,
    };

    if let Err(e) = result {
        output::failure(&format!("{:#}", e));
        std::process::exit(1);
    }
}
