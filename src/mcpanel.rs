// MCPanelRD: the controlled-side-only build of RustDesk that MCPanel installs
// and manages as a Windows service.
//
// Based on RustDesk (https://github.com/rustdesk/rustdesk), licensed under
// AGPL-3.0. Modified for MCPanel; see MCPANEL.md for the list of changes and
// SOURCE_URL for the corresponding source of every published build.

use hbb_common::{config, tokio};

/// Drives the service name, exe name, install directory, config directory and
/// IPC pipe names (\\.\pipe\MCPanelRD\query...).
pub const APP_NAME: &str = "MCPanelRD";

/// AGPL-3.0 §13: users interacting with this program remotely must be able
/// to obtain its source.
pub const SOURCE_URL: &str = "https://github.com/vguangshen/rustdesk/tree/mcpanel";

/// Applies the MCPanel branding and unattended defaults. Must run before any
/// `Config` access, because the config file paths derive from APP_NAME.
pub fn apply() {
    *config::APP_NAME.write().unwrap() = APP_NAME.to_owned();

    {
        // DEFAULT_SETTINGS: MCPanel can still change these at runtime through
        // `--option <key> <value>` (OVERWRITE_SETTINGS could not be changed).
        let mut defaults = config::DEFAULT_SETTINGS.write().unwrap();
        for (key, value) in [
            // Unattended access: only the permanent password set by MCPanel,
            // no click-to-accept prompt, connection manager window hidden.
            ("approve-mode", "password"),
            ("verification-method", "use-permanent-password"),
            ("allow-hide-cm", "Y"),
            // MCPanel owns updates; never contact api.rustdesk.com.
            ("enable-check-update", "N"),
            ("allow-auto-update", "N"),
            ("enable-lan-discovery", "N"),
        ] {
            defaults.insert(key.to_owned(), value.to_owned());
        }

        // Optional self-hosted servers baked in by CI (repository variables).
        for (key, value) in [
            ("custom-rendezvous-server", option_env!("MCPANEL_RENDEZVOUS_SERVER")),
            ("relay-server", option_env!("MCPANEL_RELAY_SERVER")),
            ("api-server", option_env!("MCPANEL_API_SERVER")),
            ("key", option_env!("MCPANEL_KEY")),
        ] {
            if let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) {
                defaults.insert(key.to_owned(), value.to_owned());
            }
        }
    }

    // Controlled side only: no outgoing-connection UI.
    config::HARD_SETTINGS
        .write()
        .unwrap()
        .insert("conn-type".to_owned(), "incoming".to_owned());

    let mut builtin = config::BUILTIN_SETTINGS.write().unwrap();
    for (key, value) in [
        ("hide-tray", "Y"),
        ("allow-command-line-settings-when-settings-disabled", "Y"),
    ] {
        builtin.insert(key.to_owned(), value.to_owned());
    }
    // Without an explicit API server, do not register the device anywhere
    // (the fallback would be admin.rustdesk.com).
    if option_env!("MCPANEL_API_SERVER").map_or(true, |v| v.trim().is_empty()) {
        builtin.insert("register-device".to_owned(), "N".to_owned());
    }
}

/// Remote link (link / QR code access from a browser). MCPanel writes
/// `<key>:<expiry unix seconds>` with `--option mcpanel-link <value>` and clears
/// it with an empty value. While it is unexpired, the key is accepted as a
/// password, so the web page signs in without asking anything; the permanent
/// password and the native client keep working unchanged. One link at a time:
/// replacing or clearing the option ends the sessions opened with the old key.
pub const LINK_OPTION: &str = "mcpanel-link";

/// Shorter keys are refused, so a mistyped value can never open the device.
const LINK_KEY_MIN_LEN: usize = 16;

/// The key of the active link, or None when there is none or it has expired.
pub fn active_link_key() -> Option<String> {
    parse_link(
        &config::Config::get_option(LINK_OPTION),
        hbb_common::get_time() / 1000,
    )
}

fn parse_link(value: &str, now_secs: i64) -> Option<String> {
    let (key, expiry) = value.trim().rsplit_once(':')?;
    let expiry: i64 = expiry.trim().parse().ok()?;
    if key.len() < LINK_KEY_MIN_LEN || key.contains(char::is_whitespace) || now_secs >= expiry {
        return None;
    }
    Some(key.to_owned())
}

#[cfg(test)]
mod tests {
    use super::parse_link;

    const KEY: &str = "AbCdEfGhIjKlMnOpQrSt";

    #[test]
    fn accepts_an_unexpired_link() {
        assert_eq!(parse_link(&format!("{KEY}:2000"), 1999).as_deref(), Some(KEY));
    }

    #[test]
    fn refuses_expired_empty_short_or_malformed_links() {
        assert_eq!(parse_link(&format!("{KEY}:2000"), 2000), None);
        assert_eq!(parse_link("", 0), None);
        assert_eq!(parse_link("short:2000", 0), None);
        assert_eq!(parse_link(KEY, 0), None);
        assert_eq!(parse_link(&format!("{KEY}:never"), 0), None);
    }
}

/// `MCPanelRD.exe --mcpanel-status`: prints one JSON line describing the
/// running server for MCPanel, e.g.
/// `{"server_running":true,"id":"123456789","online":true,...}`.
/// Exit code 0 when the server answered, 1 when it could not be reached.
pub fn print_status() -> i32 {
    let status = query_status();
    let running = status["server_running"].as_bool().unwrap_or(false);
    println!("{}", status);
    if running {
        0
    } else {
        1
    }
}

#[tokio::main(flavor = "current_thread")]
async fn query_status() -> serde_json::Value {
    use crate::ipc::Data;

    const TIMEOUT_MS: u64 = 1_000;
    let mut status = serde_json::json!({
        "server_running": false,
        "app_name": APP_NAME,
        "version": crate::VERSION,
        "source": SOURCE_URL,
        // This build understands the mcpanel-link option (remote link / QR code).
        "remote_link": true,
    });
    let mut conn = match crate::ipc::connect(TIMEOUT_MS, "").await {
        Ok(conn) => conn,
        Err(err) => {
            status["error"] = err.to_string().into();
            return status;
        }
    };
    // The server authorizes a client only after accepting the pipe and drops
    // rejected ones (different session without elevation, or another exe
    // path), so the server counts as reachable only once it has answered.
    for name in ["id", "permanent-password-set"] {
        if conn
            .send(&Data::Config((name.to_owned(), None)))
            .await
            .is_err()
        {
            break;
        }
        if let Ok(Some(Data::Config((key, Some(value))))) = conn.next_timeout(TIMEOUT_MS).await {
            status["server_running"] = true.into();
            match key.as_str() {
                "id" => status["id"] = value.into(),
                "permanent-password-set" => {
                    status["permanent_password_set"] = (value.trim() == "Y").into()
                }
                _ => {}
            }
        }
    }
    if status["server_running"] != true {
        status["error"] = "the server closed or rejected this connection".into();
        return status;
    }

    if conn.send(&Data::OnlineStatus(None)).await.is_ok() {
        if let Ok(Some(Data::OnlineStatus(Some((state, key_confirmed))))) =
            conn.next_timeout(TIMEOUT_MS).await
        {
            // Rendezvous state: >0 registered, 0 connecting, <0 offline.
            status["online"] = (state > 0).into();
            status["online_state"] = state.into();
            status["key_confirmed"] = key_confirmed.into();
        }
    }

    #[cfg(windows)]
    if conn.send(&Data::ControlledSessionCount(0)).await.is_ok() {
        if let Ok(Some(Data::ControlledSessionCount(count))) = conn.next_timeout(TIMEOUT_MS).await
        {
            status["controlled_sessions"] = count.into();
        }
    }

    status
}
