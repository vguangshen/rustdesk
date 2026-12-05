// MCPanelRD: the controlled-side-only build of RustDesk that MCPanel installs
// and manages as a Windows service.
//
// Based on RustDesk (https://github.com/rustdesk/rustdesk), licensed under
// AGPL-3.0. Modified for MCPanel; see MCPANEL.md for the list of changes and
// SOURCE_URL for the corresponding source of every published build.

use hbb_common::config;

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
