# Spec Delta

## ADDED Requirements

### Requirement: Log reading confined to the log directory
The GUI log reader SHALL accept only a bare log file name, SHALL reject names containing path separators or `..`, and SHALL resolve the file inside the resolved log directory.

#### Scenario: Path traversal attempt
- **WHEN** the frontend requests a log named `..\..\Windows\win.ini`
- **THEN** the request is rejected with an error and no file outside the log directory is read

### Requirement: WebView2 usability by version string
The application SHALL treat the WebView2 Runtime as missing when its registered version (`pv`) is absent, empty or `0.0.0.0`, and SHALL show the missing-runtime dialog in the active UI language. An already configured `WEBVIEW2_USER_DATA_FOLDER` SHALL be preserved.

#### Scenario: Runtime registered with an empty version
- **WHEN** the GUI starts and the WebView2 `pv` value is `0.0.0.0`
- **THEN** the localized missing-runtime dialog is shown instead of a blank window
