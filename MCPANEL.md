# MCPanelRD — RustDesk modified for MCPanel

MCPanelRD is a modified version of [RustDesk](https://github.com/rustdesk/rustdesk)
1.5.3, distributed under the GNU Affero General Public License v3.0 (see
`LICENCE`). It is the controlled-side remote-assistance component that MCPanel
installs and manages as a Windows service. MCPanel itself is a separate program
that controls MCPanelRD only through its command line.

RustDesk is © Purslane Tech Pte. Ltd. and the RustDesk contributors. "RustDesk"
and its logo are their marks; this build is not affiliated with or endorsed by
them.

## Corresponding source

Every published build is produced by `.github/workflows/mcpanel-windows.yml`
from the commit named in its release notes:
<https://github.com/vguangshen/rustdesk/tree/mcpanel>

## Changes from RustDesk 1.5.3 (2026-12)

- `src/mcpanel.rs` (new): compiled-in branding (`APP_NAME = MCPanelRD`, which
  renames the service, exe, install/config directories and IPC pipes) and
  unattended defaults: permanent password only, no click-to-accept prompt,
  hidden connection-manager window and tray icon, incoming connections only,
  no LAN discovery, no update checks, no device registration unless an API
  server is configured. Optional self-hosted servers can be baked in through
  the `MCPANEL_RENDEZVOUS_SERVER`, `MCPANEL_RELAY_SERVER`, `MCPANEL_API_SERVER`
  and `MCPANEL_KEY` build variables; MCPanel can still change them at runtime.
- `src/common.rs`: `load_custom_client()` applies the MCPanel settings and
  ignores `custom.txt`; `do_check_software_update()` never contacts
  api.rustdesk.com.
- `src/mcpanel.rs`, `src/core_main.rs`: `--mcpanel-status` prints one JSON line
  (server running, ID, rendezvous online state, permanent password set,
  number of controlled sessions) for MCPanel to poll.
- `src/mcpanel.rs`, `src/server/connection.rs`: remote link. While the
  `mcpanel-link` option holds `<key>:<expiry unix seconds>` (set by MCPanel
  with `--option`), the key is accepted as a password, so the web page opened
  from the link or its QR code signs in without asking anything. Sessions
  opened with a key end within a second once the option is cleared, replaced
  or expires. The permanent password and the native client are unchanged.
- `src/updater.rs`: the built-in auto-updater is disabled (MCPanel delivers
  updates).
- `src/platform/windows.rs`: server settings encoded in the exe file name are
  ignored.
- `flutter/windows/CMakeLists.txt`, `flutter/windows/runner/Runner.rc`: exe
  name `MCPanelRD.exe` and version-resource strings.
- `flutter/windows/runner/main.cpp`: an empty command-line argument (used by
  `--option <key> ""` to clear an option) no longer aborts the process.
- `.github/workflows/mcpanel-windows.yml` (new): Windows x64 build and release.
