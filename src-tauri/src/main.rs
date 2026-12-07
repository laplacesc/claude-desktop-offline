#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod commands;

use claude_core::portable::{PortableConfig, PortablePaths};
use commands::AppState;
use std::sync::Mutex;

fn main() {
    let paths = PortablePaths::resolve_current();
    let config = PortableConfig::load(&paths.config_path);
    let raw_args: Vec<std::ffi::OsString> = std::env::args_os().collect();

    if raw_args.len() > 1 {
        let parsed = match cli::parse_cli_from(&raw_args) {
            Ok(a) => a,
            Err(e) => {
                claude_win::attach_parent_console_if_needed();
                let _ = e.print();
                std::process::exit(if e.use_stderr() { 2 } else { 0 });
            }
        };

        if let Some(pipe) = parsed.elevated_worker {
            let sid = parsed.expected_sid.unwrap_or_default();
            let code = claude_win::elevation::serve_elevated_worker(&pipe, &sid, &paths);
            std::process::exit(code);
        }

        if let Some(cmd) = parsed.command {
            claude_win::attach_parent_console_if_needed();
            let code = cli::run_cli_command(cmd, &paths, config.language);
            std::process::exit(code);
        }
    }

    // GUI mode
    if !claude_win::ensure_webview2_or_notify(config.language) {
        std::process::exit(1);
    }

    // Respect a user data folder configured by the environment; otherwise keep it portable.
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none_or(|v| v.is_empty()) {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &paths.webview_udf_dir);
    }

    let app_state = AppState {
        paths,
        download_cancel: Mutex::new(None),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::get_app_bootstrap,
            commands::inspect_package,
            commands::update_config,
            commands::start_download,
            commands::cancel_download,
            commands::start_install,
            commands::get_uninstall_inventory,
            commands::start_uninstall,
            commands::list_logs,
            commands::read_log,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Claude-Offline Tauri application");
}
