## ADDED Requirements

### Requirement: Self-contained embedded frontend in portable release builds
The portable `Claude-Offline.exe` binary compiled via the workspace release build (`cargo build --release -p claude-offline`) SHALL compile with Tauri's `custom-protocol` feature enabled by default so that the built `ui/dist` assets are embedded into the single executable and served offline without connecting to any local development server (`http://localhost:1420`). Local live-reload development against `devUrl` MAY opt out explicitly via `--no-default-features`.

#### Scenario: Standalone release launch without a dev server
- **WHEN** a user copies the release-built `Claude-Offline.exe` into an isolated offline directory with no Vite or localhost server running and launches it with no arguments
- **THEN** the WebView2 window loads the embedded frontend assets via Tauri's custom protocol and renders the interactive desktop workbench rather than `ERR_CONNECTION_REFUSED` against `http://localhost:1420`

#### Scenario: Live-reload development opt-out
- **WHEN** a developer runs the application with `--no-default-features` alongside the Vite dev server on `http://localhost:1420`
- **THEN** the debug/dev build connects to `devUrl` for hot-reload development while release builds remain self-contained by default
