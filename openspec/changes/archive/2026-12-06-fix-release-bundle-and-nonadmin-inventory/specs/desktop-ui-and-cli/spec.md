## MODIFIED Requirements

### Requirement: Uninstall inventory, separated opt-in cleanup, and safety boundaries
The Uninstall view SHALL display a five-item pre-uninstall inventory (MSIX packages, all-user provisioning, `CoworkVMService`, legacy Squirrel, running owned processes) with manual refresh, a default-checked safe process kill option excluding `claude-code-helper`, and a visually separated opt-in section with three default-unchecked items (app data, high-risk `~/.claude`, `ANTHROPIC_*` env vars) plus a safety boundary notice. Entering or refreshing the Uninstall view as a standard (non-elevated) user SHALL populate real inventory values instead of stalling on placeholder dashes (`—`), and if inventory detection fails, the view SHALL surface a localized non-blocking error banner with retry capability rather than silently remaining in an indefinite loading state.

#### Scenario: Default safe state on entering Uninstall view
- **WHEN** the user opens the Uninstall view
- **THEN** the three opt-in cleanup checkboxes default to unchecked with monospace path or detected `ANTHROPIC_*` variable tags, `~/.claude` is marked high-risk, and the safety boundary notice states Windows may remove packaged app data while external firewall rules are never auto-deleted

#### Scenario: Non-elevated user loads live pre-uninstall inventory
- **WHEN** a non-elevated standard user navigates to the Uninstall view or clicks Refresh
- **THEN** all five inventory cards populate with actual detected host counts and states (e.g., `0`, absent/running service status, `0` processes) without requiring UAC elevation

#### Scenario: Surfacing inventory detection failure with retry
- **WHEN** the `get_uninstall_inventory` IPC call rejects with an error
- **THEN** the Uninstall view exits the loading placeholder state, displays a localized error banner describing the failure, and keeps the Refresh button enabled so the user can retry detection
