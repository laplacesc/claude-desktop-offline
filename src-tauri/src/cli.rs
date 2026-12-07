use clap::{Parser, Subcommand};
use claude_core::downloader::{download_official_package, DownloadSourceOverrides};
use claude_core::error::AppError;
use claude_core::i18n::Language;
use claude_core::platform::{
    execute_install, execute_uninstall, InstallRequest, InstallResult, UninstallRequest,
    UninstallResult,
};
use claude_core::portable::PortablePaths;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Parser)]
#[command(
    name = "Claude-Offline",
    version,
    about = "Portable Windows offline installer, downloader, and uninstaller for Claude Desktop"
)]
pub struct CliArgs {
    /// Hidden internal flag used by UAC elevated worker process
    #[arg(long = "elevated-worker", hide = true)]
    pub elevated_worker: Option<String>,

    #[arg(long = "expected-sid", hide = true)]
    pub expected_sid: Option<String>,

    #[command(subcommand)]
    pub command: Option<CliCommand>,
}

/// Parses arguments as OS strings so a non-UTF-8 argument becomes a clap error instead of a panic.
pub fn parse_cli_from<I, T>(args: I) -> Result<CliArgs, clap::Error>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    CliArgs::try_parse_from(args)
}

#[derive(Debug, Subcommand)]
pub enum CliCommand {
    /// Inspect host environment, installed Claude packages, CoworkVMService, and Squirrel state
    Status {
        #[arg(long)]
        json: bool,
    },
    /// Download official Claude Desktop MSIX from claude.ai redirect + downloads.claude.ai
    Download {
        #[arg(long)]
        arch: Option<String>,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        json: bool,
    },
    /// Install or upgrade Claude Desktop from a verified local MSIX package
    Install {
        #[arg(long)]
        package: Option<String>,
        #[arg(long)]
        drive: Option<String>,
        #[arg(long)]
        force: bool,
        #[arg(long = "skip-provision")]
        skip_provision: bool,
        #[arg(long = "allow-downgrade")]
        allow_downgrade: bool,
        #[arg(long)]
        json: bool,
    },
    /// Uninstall Claude Desktop (MSIX, Provisioned, CoworkVMService, and legacy Squirrel)
    Uninstall {
        #[arg(long)]
        force: bool,
        #[arg(long = "remove-user-data")]
        remove_user_data: bool,
        #[arg(long = "remove-cli-config")]
        remove_cli_config: bool,
        #[arg(long = "clean-env-vars")]
        clean_env_vars: bool,
        #[arg(long = "clean-firewall")]
        clean_firewall: bool,
        #[arg(long)]
        json: bool,
    },
}

pub fn run_cli_command(cmd: CliCommand, paths: &PortablePaths, lang: Language) -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Failed to start async runtime: {e}");
            return 1;
        }
    };

    rt.block_on(async move {
        match cmd {
            CliCommand::Status { json } => run_status(paths, json, lang),
            CliCommand::Download { arch, force, json } => {
                run_download(paths, arch, force, json, lang).await
            }
            CliCommand::Install {
                package,
                drive,
                force,
                skip_provision,
                allow_downgrade,
                json,
            } => run_install(
                paths,
                InstallRequest {
                    package_path: package,
                    drive,
                    force,
                    skip_provision,
                    allow_downgrade,
                    lang,
                },
                json,
            ),
            CliCommand::Uninstall {
                force,
                remove_user_data,
                remove_cli_config,
                clean_env_vars,
                clean_firewall,
                json,
            } => run_uninstall(
                paths,
                UninstallRequest {
                    force,
                    remove_user_data,
                    remove_cli_config,
                    clean_env_vars,
                    clean_firewall,
                    lang,
                },
                json,
            ),
        }
    })
}

fn print_err(err: &AppError, json: bool, lang: Language) -> i32 {
    let structured = err.to_structured(lang);
    if json {
        if let Ok(s) = serde_json::to_string_pretty(&structured) {
            println!("{s}");
        }
    } else {
        eprintln!("[{}] {}", structured.code, structured.message);
        if let Some(hr) = structured.hresult {
            eprintln!("HRESULT: {hr}");
        }
        if let Some(hint) = structured.hint {
            eprintln!("Hint: {hint}");
        }
    }
    1
}

fn run_status(paths: &PortablePaths, json: bool, lang: Language) -> i32 {
    let adapter = claude_win::create_platform_adapter();
    match adapter.host_status(paths) {
        Ok(host) => {
            if json {
                match serde_json::to_string_pretty(&host) {
                    Ok(s) => println!("{s}"),
                    Err(e) => {
                        eprintln!("JSON serialization error: {e}");
                        return 1;
                    }
                }
            } else {
                println!(
                    "OS: {} (Build {}) [{}]",
                    host.os_caption, host.os_build, host.arch
                );
                println!(
                    "Elevated: {} | Sideloading: {}",
                    host.is_elevated, host.sideloading_enabled
                );
                println!(
                    "Portable Root: {} (read_only={})",
                    host.portable_paths.exe_dir.display(),
                    host.portable_paths.read_only_mode
                );
                println!("Installed MSIX: {}", host.installed_packages.len());
                for pkg in &host.installed_packages {
                    println!(
                        "  - {} v{} ({}) @ {}",
                        pkg.full_name,
                        pkg.version,
                        pkg.architecture,
                        pkg.install_location.as_deref().unwrap_or("<unknown>")
                    );
                }
                println!("Provisioned: {}", host.provisioned_present);
                println!(
                    "CoworkVMService: exists={} state={} code={} orphan_reg={}",
                    host.service_status.exists,
                    host.service_status.state,
                    host.service_status.query_code,
                    host.service_status.orphan_registry_present
                );
                println!("Legacy Squirrel: {}", host.squirrel_status.installed);
                println!(
                    "Windows Servicing Pending Reboot: {}",
                    host.servicing_status.pending_reboot
                );
            }
            0
        }
        Err(e) => print_err(&e, json, lang),
    }
}

async fn run_download(
    paths: &PortablePaths,
    arch: Option<String>,
    force: bool,
    json: bool,
    lang: Language,
) -> i32 {
    let adapter = claude_win::create_platform_adapter();
    let target_arch = arch.unwrap_or_else(|| {
        adapter
            .host_status(paths)
            .map(|h| h.arch)
            .unwrap_or_else(|_| "x64".to_string())
    });

    if target_arch != "x64" && target_arch != "arm64" {
        eprintln!("Invalid architecture '{target_arch}': expected x64 or arm64");
        return 2;
    }

    let cancel = CancellationToken::new();
    let overrides = DownloadSourceOverrides::default();

    match download_official_package(
        &target_arch,
        &paths.pkg_dir,
        force,
        adapter.as_ref(),
        cancel,
        &overrides,
        |ev| {
            if !json {
                if let Some(total) = ev.total_bytes.filter(|t| *t > 0) {
                    let pct = (ev.downloaded_bytes as f64 / total as f64) * 100.0;
                    eprint!("\r[{}] {:5.1}% ({}/{})      ", ev.phase, pct, ev.downloaded_bytes, total);
                } else {
                    eprintln!("[{}] {}", ev.phase, ev.file);
                }
            }
        },
    )
    .await
    {
        Ok(res) => {
            if json {
                if let Ok(s) = serde_json::to_string_pretty(&res) {
                    println!("{s}");
                }
            } else {
                eprintln!();
                println!(
                    "Downloaded Claude v{} ({}) -> {} (size={}, reused={})",
                    res.version, res.arch, res.msix_path, res.size_bytes, res.reused
                );
            }
            0
        }
        Err(e) => {
            if !json {
                eprintln!();
            }
            print_err(&e, json, lang)
        }
    }
}

fn run_install(paths: &PortablePaths, req: InstallRequest, json: bool) -> i32 {
    let lang = req.lang;
    let adapter = claude_win::create_platform_adapter();
    let is_elevated = adapter.host_status(paths).is_ok_and(|h| h.is_elevated);

    let mut on_event = |ev: claude_core::platform::DeploymentStepEvent| {
        if !json {
            println!("[{}/{}] ({}) {}", ev.step, ev.total_steps, ev.phase, ev.message);
        }
    };

    let result: Result<InstallResult, AppError> = if cfg!(windows) && !is_elevated {
        claude_win::elevation::run_elevated_worker(
            &claude_win::protocol::WorkerCommand::Install { request: req },
            &mut on_event,
        )
        .and_then(|val| serde_json::from_value(val).map_err(|e| AppError::Other(e.to_string())))
    } else {
        execute_install(adapter.as_ref(), paths, &req, &mut on_event)
    };

    match result {
        Ok(res) => {
            if json {
                if let Ok(s) = serde_json::to_string_pretty(&res) {
                    println!("{s}");
                }
            } else {
                println!(
                    "Install succeeded: action={} version={} provisioned={}",
                    res.action, res.installed_version, res.provisioned
                );
                if let Some(w) = res.warning {
                    eprintln!("Warning: {w}");
                }
                if let Some(lp) = res.log_path {
                    println!("Log: {lp}");
                }
            }
            0
        }
        Err(e) => print_err(&e, json, lang),
    }
}

fn run_uninstall(paths: &PortablePaths, req: UninstallRequest, json: bool) -> i32 {
    let lang = req.lang;
    let adapter = claude_win::create_platform_adapter();
    let is_elevated = adapter.host_status(paths).is_ok_and(|h| h.is_elevated);

    let mut on_event = |ev: claude_core::platform::DeploymentStepEvent| {
        if !json {
            println!("[{}/{}] ({}) {}", ev.step, ev.total_steps, ev.phase, ev.message);
        }
    };

    let result: Result<UninstallResult, AppError> = if cfg!(windows) && !is_elevated {
        claude_win::elevation::run_elevated_worker(
            &claude_win::protocol::WorkerCommand::Uninstall { request: req },
            &mut on_event,
        )
        .and_then(|val| serde_json::from_value(val).map_err(|e| AppError::Other(e.to_string())))
    } else {
        execute_uninstall(adapter.as_ref(), paths, &req, &mut on_event)
    };

    match result {
        Ok(res) => {
            if json {
                if let Ok(s) = serde_json::to_string_pretty(&res) {
                    println!("{s}");
                }
            } else {
                println!(
                    "Uninstall complete: packages={} provisioned={} squirrel={} service_absent={}",
                    res.removed_packages.len(),
                    res.removed_provisioned,
                    res.removed_squirrel,
                    res.service_absent_verified
                );
                println!("{}", res.appx_data_warning);
                println!("{}", res.firewall_notice);
            }
            0
        }
        Err(e) => print_err(&e, json, lang),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_accepts_unicode_package_path_and_flags() {
        let cli = parse_cli_from([
            "Claude-Offline",
            "install",
            "--package",
            "D:\\软件\\离线安装包\\Claude-x64.msix",
            "--drive",
            "E:",
            "--allow-downgrade",
            "--skip-provision",
            "--json",
        ])
        .unwrap();
        match cli.command {
            Some(CliCommand::Install {
                package,
                drive,
                force,
                skip_provision,
                allow_downgrade,
                json,
            }) => {
                assert_eq!(package.as_deref(), Some("D:\\软件\\离线安装包\\Claude-x64.msix"));
                assert_eq!(drive.as_deref(), Some("E:"));
                assert!(allow_downgrade && skip_provision && json);
                assert!(!force);
            }
            other => panic!("expected install subcommand, got {other:?}"),
        }
    }

    #[test]
    fn uninstall_cleanup_flags_are_opt_in() {
        let cli = parse_cli_from(["Claude-Offline", "uninstall", "--clean-env-vars", "--force"]).unwrap();
        match cli.command {
            Some(CliCommand::Uninstall {
                force,
                remove_user_data,
                remove_cli_config,
                clean_env_vars,
                clean_firewall,
                json,
            }) => {
                assert!(force && clean_env_vars);
                assert!(!remove_user_data && !remove_cli_config && !clean_firewall && !json);
            }
            other => panic!("expected uninstall subcommand, got {other:?}"),
        }
    }

    #[test]
    fn unknown_flag_is_a_usage_error() {
        let err = parse_cli_from(["Claude-Offline", "install", "--no-such-flag"]).unwrap_err();
        assert!(err.use_stderr());
    }

    #[cfg(windows)]
    #[test]
    fn non_utf8_argument_is_a_usage_error_not_a_panic() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        // A lone UTF-16 surrogate cannot be converted to UTF-8.
        let bad = OsString::from_wide(&[u16::from(b'D'), u16::from(b':'), 0xD800]);
        let args = [
            OsString::from("Claude-Offline"),
            OsString::from("install"),
            OsString::from("--package"),
            bad,
        ];
        let err = parse_cli_from(args).unwrap_err();
        assert!(err.use_stderr());
    }
}
