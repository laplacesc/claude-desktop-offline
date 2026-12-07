use claude_core::error::StructuredError;
use claude_core::i18n::Language;
use claude_core::platform::{
    DeploymentStepEvent, InstallRequest, InstallResult, UninstallRequest, UninstallResult,
};
use claude_win::NonWindowsStub;
use claude_win::protocol::{WorkerCommand, WorkerMessage, reconcile_worker_outcome};

#[test]
fn worker_command_and_message_roundtrip() {
    let cmd = WorkerCommand::Install {
        request: InstallRequest {
            package_path: Some("pkg/Claude-x64.msix".to_string()),
            drive: Some("D:\\".to_string()),
            force: false,
            skip_provision: false,
            allow_downgrade: true,
            lang: Language::ZhCn,
        },
    };
    let json = serde_json::to_string(&cmd).unwrap();
    let parsed: WorkerCommand = serde_json::from_str(&json).unwrap();
    match parsed {
        WorkerCommand::Install { request } => {
            assert_eq!(request.drive.as_deref(), Some("D:\\"));
            assert!(request.allow_downgrade);
        }
        _ => panic!("unexpected command variant"),
    }

    let ev_msg = WorkerMessage::Event {
        event: DeploymentStepEvent {
            step: 2,
            total_steps: 6,
            phase: "verify".to_string(),
            message: "Verifying".to_string(),
            progress_pct: Some(15),
        },
    };
    let ev_json = serde_json::to_string(&ev_msg).unwrap();
    assert!(matches!(
        serde_json::from_str::<WorkerMessage>(&ev_json).unwrap(),
        WorkerMessage::Event { .. }
    ));

    let done_msg = WorkerMessage::UninstallDone {
        exit_code: 0,
        result: Some(UninstallResult {
            removed_packages: vec!["Claude_18.35363.2.0_x64__pzs8sxrjxfjjc".to_string()],
            removed_provisioned: true,
            removed_squirrel: false,
            service_absent_verified: true,
            service_query_code: 1060,
            terminated_pids: vec![123],
            removed_user_data_dirs: Vec::new(),
            removed_cli_config: false,
            removed_env_vars: Vec::new(),
            firewall_notice: "preserved".to_string(),
            appx_data_warning: "AppX container cleared by Windows".to_string(),
            log_path: None,
        }),
        error: None,
    };
    let done_json = serde_json::to_string(&done_msg).unwrap();
    assert!(matches!(
        serde_json::from_str::<WorkerMessage>(&done_json).unwrap(),
        WorkerMessage::UninstallDone { exit_code: 0, .. }
    ));

    let _uninst_cmd = WorkerCommand::Uninstall {
        request: UninstallRequest {
            force: true,
            remove_user_data: false,
            remove_cli_config: false,
            clean_env_vars: false,
            clean_firewall: true,
            lang: Language::EnUs,
        },
    };
}

#[test]
fn reconcile_worker_outcome_rejects_broken_pipe_and_preserves_structured_error() {
    let ok_val = InstallResult {
        action: "fresh_install".to_string(),
        installed_version: "18.35363.2.0".to_string(),
        target_drive: Some("C:\\".to_string()),
        install_location: None,
        provisioned: true,
        warning: None,
        log_path: None,
    };
    assert_eq!(
        reconcile_worker_outcome(Some(0), Some(0), Some(ok_val), None)
            .unwrap()
            .installed_version,
        "18.35363.2.0"
    );

    let structured = StructuredError {
        code: "SERVICE_PRIVILEGE_REQUIRED".to_string(),
        message: "Admin required".to_string(),
        hint: Some("Approve UAC".to_string()),
        hresult: Some("0x80073D28".to_string()),
    };
    let err = reconcile_worker_outcome::<InstallResult>(Some(1), Some(1), None, Some(structured))
        .unwrap_err();
    assert_eq!(err.code, "SERVICE_PRIVILEGE_REQUIRED");
    assert_eq!(err.hresult.as_deref(), Some("0x80073D28"));

    let crashed = reconcile_worker_outcome::<InstallResult>(Some(5), None, None, None).unwrap_err();
    assert_eq!(crashed.code, "ELEVATED_WORKER_FAILED");

    let broken = reconcile_worker_outcome::<InstallResult>(Some(0), None, None, None).unwrap_err();
    assert_eq!(broken.code, "ELEVATED_PIPE_BROKEN");

    let _stub = NonWindowsStub;
}

#[test]
fn elevation_pipe_uses_app_prefix_and_rejects_bad_sid() {
    use claude_core::constants::APP_PIPE_PREFIX;
    use claude_win::elevation::{make_pipe_name, pipe_access_sddl};

    let a = make_pipe_name();
    assert!(a.starts_with(APP_PIPE_PREFIX));
    assert_ne!(a, make_pipe_name());

    assert_eq!(
        pipe_access_sddl("S-1-5-21-1004336348-1177238915-682003330-1001").unwrap(),
        "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;S-1-5-21-1004336348-1177238915-682003330-1001)"
    );
    // An empty SID previously produced the invalid ACE `(A;;GA;;;)`.
    for bad in ["", "S-", "S-1-5)(A;;GA;;;WD", "WD"] {
        assert!(pipe_access_sddl(bad).is_err(), "{bad:?} must be rejected");
    }
}

#[test]
fn webview2_empty_or_zero_version_counts_as_missing() {
    use claude_win::webview2_version_is_usable;

    assert!(webview2_version_is_usable("131.0.2903.86"));
    for missing in ["", "   ", "0.0.0.0", " 0.0.0.0 "] {
        assert!(!webview2_version_is_usable(missing), "{missing:?}");
    }
}

#[cfg(windows)]
#[test]
fn current_user_package_query_and_uninstall_inventory_succeed_without_elevation() {
    use claude_core::platform::build_uninstall_inventory;

    let adapter = claude_win::create_platform_adapter();
    let pkgs = adapter
        .find_installed_packages()
        .expect("FindPackagesByUserSecurityId(\"\") should succeed without admin rights");
    for pkg in &pkgs {
        assert!(!pkg.full_name.is_empty());
    }

    let inv = build_uninstall_inventory(adapter.as_ref())
        .expect("build_uninstall_inventory should succeed for standard users");
    assert!(!inv.service_status.state.is_empty());
}

#[cfg(windows)]
#[test]
fn host_status_servicing_ignores_pending_file_rename_operations() {
    use claude_core::portable::PortablePaths;

    let tmp = std::env::temp_dir().join("claude-offline-win-test");
    let paths = PortablePaths::resolve_from(&tmp, &std::env::temp_dir());
    let adapter = claude_win::create_platform_adapter();
    let host = adapter.host_status(&paths).expect("host_status should succeed");
    assert!(
        !host
            .servicing_status
            .reasons
            .iter()
            .any(|r| r.contains("PendingFileRenameOperations")),
        "PendingFileRenameOperations must not trigger blocking servicing_status: {:?}",
        host.servicing_status.reasons
    );
}
