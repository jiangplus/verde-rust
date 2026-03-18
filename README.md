# verde

A full-featured Matrix protocol CLI client written in Rust, built on [matrix-sdk](https://crates.io/crates/matrix-sdk).

Supports all major Matrix operations: authentication, room management, messaging (reactions, edits, replies), user profiles, media upload/download, presence, account data, push rules, and more.

## Table of Contents

- [Quick Start](#quick-start)
- [Installation](#installation)
- [Session Management](#session-management)
- [Usage](#usage)
- [Examples](#examples)
- [Command Reference](#command-reference)
  - [auth](#auth)
  - [rooms](#rooms)
  - [messages](#messages)
  - [users](#users)
  - [media](#media)
  - [server](#server)
  - [push](#push)
- [Notation](#notation)
- [Troubleshooting](#troubleshooting)

---

## Quick Start

```sh
# 1. Install (one time)
cargo install --path .

# 2. Register a new account
verde auth register -s https://generic.im -u alice -p hunter2

# 3. Create a room
verde rooms create -n "My Room" -t "A test room"

# 4. Send a message
verde messages send '!abc123:generic.im' Hello, world!

# 5. Check who you are logged in as
verde auth whoami

# 6. List all your rooms
verde rooms list

# 7. Log out when done
verde auth logout
```

---

## Installation

**Prerequisites:** Rust toolchain (1.75+). Install via [rustup](https://rustup.rs).

### Build from Source

```sh
# Clone or navigate to the verde-rust directory
cd verde-rust

# Build in release mode
cargo build --release

# The binary is at:
./target/release/verde
```

### Global Installation (System-wide)

Install `verde` into `~/.cargo/bin` so it is available from any terminal:

```sh
cd verde-rust
cargo install --path .
```

Verify the installation:

```sh
which verde
# → /Users/<you>/.cargo/bin/verde

verde --version
```

To update after code changes:

```sh
cargo install --path . --force
```

### Uninstall

```sh
cargo uninstall verde
```

To remove build artifacts as well:

```sh
cargo uninstall verde
cargo clean
```

---

## Session Management

Most commands require an active session. Credentials are stored in `~/.verde/session.json` (mode `0600`, readable only by you).

The session persists across terminal sessions — log in once and use `verde` in any new terminal.

```sh
# Log in once
verde auth login -s https://matrix.example.com -u @alice:example.com -p s3cr3t

# All subsequent commands use the saved session automatically
verde rooms list
verde messages send '!room:example.com' hello

# Check the current session
verde auth whoami

# Log out and erase the session file
verde auth logout
```

**Session file location:** `~/.verde/session.json`
**Session contains:** homeserver URL, user ID, access token, device ID

---

## Usage

```
verde [OPTIONS] <COMMAND>

Commands:
  auth      Authentication commands
  rooms     Room management commands
  messages  Message commands
  users     User commands
  media     Media commands
  server    Server commands
  push      Push notification commands
  help      Print help for a command

Options:
  -h, --help     Print help
  -V, --version  Print version
```

Get help on any command or subcommand:

```sh
verde --help
verde rooms --help
verde messages send --help
```

---

## Examples

### Authenticate

```sh
# Register a new account
verde auth register -s https://generic.im -u myusername -p mypassword

# Log in with an existing account
verde auth login -s https://generic.im -u @myusername:generic.im -p mypassword

# Check login status
verde auth whoami

# List supported login flows
verde auth flows -s https://generic.im

# Auto-discover homeserver URL for a domain
verde auth discover matrix.org
```

### Room Management

```sh
# List all joined rooms
verde rooms list

# Create a new private room
verde rooms create -n "Private Chat" -t "Just us"

# Create a public room and invite someone
verde rooms create -n "Public Lounge" --public --invite @bob:example.com

# Join a room by alias (bare alias auto-expands to #room:<homeserver>)
verde rooms join '#general'
verde rooms join '#general:matrix.org'

# Join by room ID
verde rooms join '!abc123:example.com'

# Get details about a room
verde rooms info '!abc123:example.com'

# Set room name and topic
verde rooms set-name '!abc123:example.com' "Updated Name"
verde rooms set-topic '!abc123:example.com' "New topic"

# List members
verde rooms members '!abc123:example.com'

# Manage permissions
verde rooms power-level '!abc123:example.com' @bob:example.com 50

# Leave a room
verde rooms leave '!abc123:example.com'
```

### Messaging

```sh
# Send a plain-text message
verde messages send '!room:example.com' Hello, world!

# Send formatted HTML with a plain-text fallback
verde messages send-html '!room:example.com' '<b>Bold</b>' --plain 'Bold'

# Send a notice (bot-style message)
verde messages notice '!room:example.com' "Deploy complete."

# Send an emote action
verde messages emote '!room:example.com' waves hello

# View recent messages
verde messages timeline '!room:example.com' -n 10

# React to a message
verde messages react '!room:example.com' '$eventId' '👍'

# Reply to a message
verde messages reply '!room:example.com' '$eventId' "Agreed!"

# Edit a previously sent message
verde messages edit '!room:example.com' '$eventId' "Corrected text"

# Delete a message
verde messages redact '!room:example.com' '$eventId' -r "Off-topic"

# Mark all messages as read
verde messages read '!room:example.com'

# Send typing notification
verde messages typing '!room:example.com'
verde messages typing '!room:example.com' --stop

# Live-stream incoming messages (Ctrl+C to quit)
verde messages listen '!room:example.com'
```

### User Profiles

```sh
# Show your profile
verde users profile

# Show another user's profile
verde users profile '@bob:example.com'

# Set your display name
verde users set-name "Alice"

# List your devices
verde users devices

# Rename a device
verde users set-device-name ABCDEFGH "My Laptop"

# Set presence
verde users set-presence online -m "Working"
verde users set-presence unavailable -m "In a meeting"

# Search for users
verde users search alice
verde users search alice -l 50

# Account data (user-private key-value storage)
verde users set-account-data 'com.example.settings' '{"theme":"dark"}'
verde users account-data 'com.example.settings'
```

### Media

```sh
# Upload a file, returns mxc:// URI
verde media upload ./photo.jpg

# Upload and send an image to a room
verde media send-image '!room:example.com' ./photo.jpg

# Upload and send a file to a room
verde media send-file '!room:example.com' ./document.pdf

# Get the HTTPS download URL for an mxc:// URI
verde media url 'mxc://example.com/abc123'

# Download a file from an mxc:// URI
verde media download 'mxc://example.com/abc123' ./output.jpg
```

### Server Information

```sh
# Show homeserver URL and session info
verde server info

# List supported Matrix spec versions
verde server versions -s https://matrix.org

# Check server capabilities
verde server capabilities

# Fetch /.well-known/matrix/client for a domain
verde server well-known matrix.org

# Browse or search the public room directory
verde server public-rooms
verde server public-rooms rust -l 50
```

---

## Command Reference

### auth

Authentication and account registration.

---

#### `auth login`

Log in with a password and save the session locally.

```
verde auth login -s <url> -u <userId> -p <password> [-d <deviceName>]
```

| Option | Required | Description |
|--------|----------|-------------|
| `-s, --server <url>` | yes | Homeserver URL, e.g. `https://matrix.example.com` |
| `-u, --user <userId>` | yes | Full Matrix user ID, e.g. `@alice:example.com` |
| `-p, --password <pass>` | yes | Account password |
| `-d, --device-name <name>` | no | Device display name (default: `verde-cli`) |

```sh
verde auth login -s https://generic.im -u @alice:generic.im -p hunter2
```

---

#### `auth register`

Register a new account on a homeserver.

```
verde auth register -s <url> -u <username> -p <password>
```

| Option | Required | Description |
|--------|----------|-------------|
| `-s, --server <url>` | yes | Homeserver URL |
| `-u, --username <name>` | yes | Username (localpart only, e.g. `alice`) |
| `-p, --password <pass>` | yes | Password |

```sh
verde auth register -s https://generic.im -u alice -p hunter2
```

---

#### `auth logout`

Invalidate the server-side session and erase `~/.verde/session.json`.

```sh
verde auth logout
```

---

#### `auth whoami`

Print the user ID, device ID, and homeserver of the saved session.

```sh
verde auth whoami
```

---

#### `auth flows`

List the login flows (authentication methods) supported by a homeserver. Does not require a saved session.

```
verde auth flows -s <url>
```

```sh
verde auth flows -s https://matrix.org
```

---

#### `auth discover`

Run Matrix auto-discovery for a domain and print the resolved homeserver and identity server URLs.

```
verde auth discover <domain>
```

```sh
verde auth discover matrix.org
```

---

### rooms

Room creation, membership, and administration.

---

#### `rooms list`

List all joined rooms.

```
verde rooms list [--invites]
```

| Option | Description |
|--------|-------------|
| `--invites` | Also show rooms you have been invited to |

```sh
verde rooms list
verde rooms list --invites
```

---

#### `rooms create`

Create a new room.

```
verde rooms create -n <name> [-t <topic>] [--public] [--invite <userId>...]
```

| Option | Required | Description |
|--------|----------|-------------|
| `-n, --name <name>` | yes | Room display name |
| `-t, --topic <topic>` | no | Room topic |
| `--public` | no | Make the room public (default: private) |
| `--invite <ids>` | no | Matrix user IDs to invite immediately (repeatable) |

```sh
verde rooms create -n "My Room" -t "A test room"
verde rooms create -n "Public Lounge" --public --invite @bob:example.com
```

---

#### `rooms join`

Join a room by ID or alias. A bare alias (e.g. `#room`) is automatically expanded to `#room:<homeserver>`.

```
verde rooms join <room>
```

```sh
verde rooms join '!abc123:example.com'
verde rooms join '#general:example.com'
verde rooms join '#general'          # expands to #general:<your homeserver>
```

---

#### `rooms leave`

Leave a room.

```
verde rooms leave <roomId>
```

```sh
verde rooms leave '!abc123:example.com'
```

---

#### `rooms info`

Show details of a room (name, topic, alias, member count).

```
verde rooms info <roomId>
```

```sh
verde rooms info '!abc123:example.com'
```

---

#### `rooms members`

List all members of a room with their membership state.

```
verde rooms members <roomId>
```

```sh
verde rooms members '!abc123:example.com'
```

---

#### `rooms invite`

Invite a user to a room.

```
verde rooms invite <roomId> <userId>
```

```sh
verde rooms invite '!abc123:example.com' '@bob:example.com'
```

---

#### `rooms kick`

Remove a user from a room.

```
verde rooms kick <roomId> <userId> [-r <reason>]
```

```sh
verde rooms kick '!abc123:example.com' '@bob:example.com' -r "Spamming"
```

---

#### `rooms ban`

Ban a user from a room.

```
verde rooms ban <roomId> <userId> [-r <reason>]
```

```sh
verde rooms ban '!abc123:example.com' '@bob:example.com' -r "Violation"
```

---

#### `rooms unban`

Lift a ban on a user.

```
verde rooms unban <roomId> <userId>
```

```sh
verde rooms unban '!abc123:example.com' '@bob:example.com'
```

---

#### `rooms set-name`

Change the display name of a room.

```
verde rooms set-name <roomId> <name>
```

```sh
verde rooms set-name '!abc123:example.com' "New Room Name"
```

---

#### `rooms set-topic`

Change the topic of a room.

```
verde rooms set-topic <roomId> <topic>
```

```sh
verde rooms set-topic '!abc123:example.com' "Welcome to the chat"
```

---

#### `rooms resolve`

Resolve a room alias to its canonical room ID and list of servers.

```
verde rooms resolve <alias>
```

```sh
verde rooms resolve '#general:example.com'
```

---

#### `rooms search`

Search the public room directory.

```
verde rooms search <term> [-l <limit>] [-s <server>]
```

| Option | Description |
|--------|-------------|
| `-l, --limit <n>` | Maximum number of results (default: `20`) |
| `-s, --server <srv>` | Server to query |

```sh
verde rooms search rust
verde rooms search -l 50 -s matrix.org
```

---

#### `rooms aliases`

List the local aliases published for a room.

```
verde rooms aliases <roomId>
```

```sh
verde rooms aliases '!abc123:example.com'
```

---

#### `rooms upgrade`

Upgrade a room to a newer Matrix room version.

```
verde rooms upgrade <roomId> <version>
```

```sh
verde rooms upgrade '!abc123:example.com' 11
```

---

#### `rooms power-level`

Set the power level of a user in a room (0–100).

```
verde rooms power-level <roomId> <userId> <level>
```

| Level | Meaning |
|-------|---------|
| `0` | Default user |
| `50` | Moderator |
| `100` | Admin |

```sh
verde rooms power-level '!abc123:example.com' '@bob:example.com' 50
```

---

#### `rooms scrollback`

Fetch older message history for a room.

```
verde rooms scrollback <roomId> [-n <limit>]
```

| Option | Description |
|--------|-------------|
| `-n, --limit <n>` | Number of events to fetch (default: `20`) |

```sh
verde rooms scrollback '!abc123:example.com' -n 100
```

---

### messages

Sending, editing, and receiving messages.

---

#### `messages send`

Send a plain-text message to a room.

```
verde messages send <roomId> <text>
```

```sh
verde messages send '!abc123:example.com' "Hello, world!"
```

---

#### `messages send-html`

Send an HTML-formatted message.

```
verde messages send-html <roomId> <html> [--plain <fallback>]
```

| Option | Description |
|--------|-------------|
| `--plain <text>` | Plain-text fallback for clients that don't render HTML |

```sh
verde messages send-html '!abc123:example.com' '<b>Hello</b>' --plain Hello
```

---

#### `messages notice`

Send a notice (bot-style message, conventionally not replied to by other bots).

```
verde messages notice <roomId> <text>
```

```sh
verde messages notice '!abc123:example.com' "Deploy complete."
```

---

#### `messages emote`

Send an emote action (`* user waves`).

```
verde messages emote <roomId> <text>
```

```sh
verde messages emote '!abc123:example.com' "waves hello"
```

---

#### `messages reply`

Reply to a specific event.

```
verde messages reply <roomId> <eventId> <text>
```

```sh
verde messages reply '!abc123:example.com' '$xyz:example.com' "Agreed!"
```

---

#### `messages react`

React to a message with an emoji or text key.

```
verde messages react <roomId> <eventId> <key>
```

```sh
verde messages react '!abc123:example.com' '$xyz:example.com' 👍
verde messages react '!abc123:example.com' '$xyz:example.com' '+1'
```

---

#### `messages edit`

Edit a previously sent message (creates an `m.replace` relation).

```
verde messages edit <roomId> <eventId> <newText>
```

```sh
verde messages edit '!abc123:example.com' '$xyz:example.com' "Corrected text"
```

---

#### `messages redact`

Redact (delete) an event.

```
verde messages redact <roomId> <eventId> [-r <reason>]
```

| Option | Description |
|--------|-------------|
| `-r, --reason <reason>` | Reason for redaction |

```sh
verde messages redact '!abc123:example.com' '$xyz:example.com' -r "Off-topic"
```

---

#### `messages timeline`

Print recent messages from a room's timeline.

```
verde messages timeline <roomId> [-n <limit>] [--all]
```

| Option | Description |
|--------|-------------|
| `-n, --limit <n>` | Number of messages to show (default: `30`) |
| `--all` | Include all event types, not just `m.room.message` |

```sh
verde messages timeline '!abc123:example.com'
verde messages timeline '!abc123:example.com' -n 100 --all
```

---

#### `messages read`

Mark all messages in a room as read (sends a read receipt for the latest event).

```
verde messages read <roomId>
```

```sh
verde messages read '!abc123:example.com'
```

---

#### `messages typing`

Send a typing notification.

```
verde messages typing <roomId> [--stop] [-t <ms>]
```

| Option | Description |
|--------|-------------|
| `--stop` | Send a stop-typing notification |
| `-t, --timeout <ms>` | Typing timeout in milliseconds (default: `5000`) |

```sh
verde messages typing '!abc123:example.com'
verde messages typing '!abc123:example.com' --stop
```

---

#### `messages event`

Send a custom event type to a room.

```
verde messages event <roomId> <eventType> <jsonContent>
```

```sh
verde messages event '!abc123:example.com' 'com.example.ping' '{"message":"ping"}'
```

---

#### `messages state`

Send a state event to a room.

```
verde messages state <roomId> <eventType> <jsonContent> [-k <stateKey>]
```

| Option | Description |
|--------|-------------|
| `-k, --state-key <key>` | State key (default: empty string) |

```sh
verde messages state '!abc123:example.com' 'm.room.topic' '{"topic":"New topic"}'
```

---

#### `messages get-event`

Fetch a single event by ID and print it as JSON.

```
verde messages get-event <roomId> <eventId>
```

```sh
verde messages get-event '!abc123:example.com' '$xyz:example.com'
```

---

#### `messages listen`

Live-stream incoming messages in a room. Blocks until interrupted with `Ctrl+C`.

```
verde messages listen <roomId>
```

```sh
verde messages listen '!abc123:example.com'
```

---

### users

User profiles, presence, account data, and devices.

---

#### `users whoami`

Print your user ID and device ID from the current session.

```sh
verde users whoami
```

---

#### `users profile`

Show a user's display name and avatar. Defaults to your own profile.

```
verde users profile [userId]
```

```sh
verde users profile
verde users profile '@bob:example.com'
```

---

#### `users set-name`

Set your display name.

```
verde users set-name <displayName>
```

```sh
verde users set-name "Alice"
```

---

#### `users set-avatar`

Set your avatar using an `mxc://` URI. Upload a file first with `media upload`.

```
verde users set-avatar <mxcUrl>
```

```sh
verde users set-avatar 'mxc://example.com/abcdef'
```

---

#### `users search`

Search the user directory for a display name or user ID fragment.

```
verde users search <term> [-l <limit>]
```

| Option | Description |
|--------|-------------|
| `-l, --limit <n>` | Maximum number of results (default: `20`) |

```sh
verde users search alice
verde users search alice -l 50
```

---

#### `users presence`

Get the presence status of a user. Defaults to your own presence.

```
verde users presence [userId]
```

```sh
verde users presence
verde users presence '@bob:example.com'
```

---

#### `users set-presence`

Set your presence state.

```
verde users set-presence <state> [-m <message>]
```

| State | Meaning |
|-------|---------|
| `online` | Available |
| `offline` | Offline |
| `unavailable` | Away / busy |

| Option | Description |
|--------|-------------|
| `-m, --message <msg>` | Optional status message |

```sh
verde users set-presence online
verde users set-presence unavailable -m "In a meeting"
```

---

#### `users account-data`

Retrieve a global account data entry as JSON.

```
verde users account-data <type>
```

```sh
verde users account-data 'm.push_rules'
verde users account-data 'm.direct'
```

---

#### `users set-account-data`

Set a global account data entry.

```
verde users set-account-data <type> <jsonContent>
```

```sh
verde users set-account-data 'com.example.settings' '{"theme":"dark"}'
```

---

#### `users devices`

List all devices registered to your account.

```sh
verde users devices
```

---

#### `users set-device-name`

Rename a device.

```
verde users set-device-name <deviceId> <name>
```

```sh
verde users set-device-name ABCDEFGH "My Laptop"
```

---

#### `users delete-device`

Delete a device from your account (requires password confirmation).

```
verde users delete-device <deviceId> -p <password>
```

```sh
verde users delete-device ABCDEFGH -p hunter2
```

---

#### `users 3pids`

List third-party identifiers (email addresses, phone numbers) bound to your account.

```sh
verde users 3pids
```

---

### media

File upload and download.

---

#### `media upload`

Upload a local file to the homeserver's media store. Returns the `mxc://` URI.

```
verde media upload <filePath> [-n <name>] [-t <mimeType>]
```

| Option | Description |
|--------|-------------|
| `-n, --name <name>` | Override the upload file name |
| `-t, --type <mime>` | Override the MIME type |

```sh
verde media upload ./photo.jpg
verde media upload ./report.pdf -n "Q4 Report" -t application/pdf
```

---

#### `media send-image`

Upload a local image and send it to a room in a single step.

```
verde media send-image <roomId> <filePath> [-n <name>]
```

```sh
verde media send-image '!abc123:example.com' ./photo.jpg
```

---

#### `media send-file`

Upload a local file and send it to a room in a single step.

```
verde media send-file <roomId> <filePath> [-n <name>]
```

```sh
verde media send-file '!abc123:example.com' ./document.pdf
```

---

#### `media url`

Convert an `mxc://` URI to a full HTTPS download URL without downloading.

```
verde media url <mxcUri>
```

```sh
verde media url 'mxc://example.com/abcdef'
# → https://example.com/_matrix/client/v1/media/download/example.com/abcdef
```

---

#### `media download`

Download a media file from an `mxc://` URI to disk (uses authenticated endpoint).

```
verde media download <mxcUri> [destPath]
```

If `destPath` is omitted, the file is saved to the current directory using the media ID as the filename.

```sh
verde media download 'mxc://example.com/abcdef'
verde media download 'mxc://example.com/abcdef' ./output/photo.jpg
```

---

### server

Homeserver metadata and public room directory.

---

#### `server info`

Show the homeserver URL, user ID, and device ID from the current session.

```sh
verde server info
```

---

#### `server versions`

List Matrix specification versions (and unstable features) supported by any homeserver. Does not require a saved session.

```
verde server versions -s <url>
```

```sh
verde server versions -s https://matrix.org
```

---

#### `server capabilities`

Show the capability set advertised by your homeserver (e.g. supported room versions, password change support).

```sh
verde server capabilities
```

---

#### `server well-known`

Fetch and print `/.well-known/matrix/client` for any domain.

```
verde server well-known <domain>
```

```sh
verde server well-known matrix.org
```

---

#### `server public-rooms`

Browse or search the public room directory.

```
verde server public-rooms [term] [-l <limit>] [-s <server>]
```

| Option | Description |
|--------|-------------|
| `-l, --limit <n>` | Maximum number of results (default: `20`) |
| `-s, --server <srv>` | Query a specific server's directory |

```sh
verde server public-rooms
verde server public-rooms rust -l 50
verde server public-rooms -s matrix.org
```

---

#### `server turn`

Print the TURN server credentials issued by the homeserver (used for VoIP).

```sh
verde server turn
```

**Note:** Not all homeservers support the TURN endpoint. If the command fails with a 404, the server does not provide TURN credentials.

---

### push

Push notification rules and pushers.

---

#### `push list`

List all push rules grouped by kind (`override`, `content`, `room`, `sender`, `underride`).

```sh
verde push list
```

---

#### `push enable`

Enable a push rule.

```
verde push enable <ruleId>
```

```sh
verde push enable myKeyword
```

---

#### `push disable`

Disable a push rule without deleting it.

```
verde push disable <ruleId>
```

```sh
verde push disable myKeyword
```

---

#### `push delete`

Permanently delete a push rule.

```
verde push delete <ruleId>
```

```sh
verde push delete myKeyword
```

---

#### `push add-content`

Add a content push rule that triggers on messages matching a keyword pattern.

```
verde push add-content <ruleId> <pattern> [-a <actionsJson>]
```

| Option | Description |
|--------|-------------|
| `-a, --actions <json>` | JSON actions array (default: notify + sound) |

```sh
verde push add-content alert-me "urgent"
verde push add-content alert-me "urgent" -a '["notify",{"set_tweak":"highlight"}]'
```

---

#### `push pushers`

List all registered pushers (HTTP push gateways) on your account.

```sh
verde push pushers
```

---

## Notation

| Symbol | Meaning |
|--------|---------|
| `<arg>` | Required argument |
| `[arg]` | Optional argument |
| `!abc:server` | Matrix room ID format |
| `#alias:server` | Matrix room alias format |
| `@user:server` | Matrix user ID format |
| `$event:server` | Matrix event ID format |
| `mxc://server/id` | Matrix content URI format |

---

## Troubleshooting

### "Not logged in" or session file not found

The session file is stored at `~/.verde/session.json`. If it is missing:

```sh
verde auth whoami   # confirm no session exists
verde auth login -s https://matrix.example.com -u @alice:example.com -p s3cr3t
```

### Commands slow or appear to hang

Some commands perform a `sync_once` to fetch current room state before acting. On large accounts or slow networks this can take several seconds. Press `Ctrl+C` to cancel and retry.

### HTTP 401 or "Unauthorized"

Your access token has expired. Log out and log back in:

```sh
verde auth logout
verde auth login -s https://matrix.example.com -u @alice:example.com -p s3cr3t
```

### HTTP 403 or "Forbidden" on media download

Matrix v1.11+ servers require authentication for media downloads (MSC3916). `verde media download` sends the Bearer token automatically. If you get 403, confirm your session is valid with `verde auth whoami`.

### Bare alias not expanding

Bare aliases like `#room` are automatically expanded to `#room:<homeserver>` in `rooms join` only. For all other commands use the full form: `#room:example.com`.

### Invalid JSON errors

Wrap JSON in single quotes to prevent shell interpretation of double quotes:

```sh
verde messages event '!room:srv' 'com.example.type' '{"key":"value"}'
verde users set-account-data 'com.example.cfg' '{"theme":"dark","lang":"en"}'
```

Validate JSON with `jq` before passing it:

```sh
echo '{"key":"value"}' | jq .
```

### `cargo install` fails

Ensure you have the Rust toolchain installed and up to date:

```sh
rustup update stable
cargo install --path . --force
```

---

## Related

- [vector](../vector/) — equivalent JavaScript CLI built on matrix-js-sdk
- [Matrix Protocol Spec](https://spec.matrix.org/)
- [matrix-sdk on crates.io](https://crates.io/crates/matrix-sdk)
- [matrix-rust-sdk on GitHub](https://github.com/matrix-org/matrix-rust-sdk)

---

**Built with [matrix-sdk](https://crates.io/crates/matrix-sdk)**
