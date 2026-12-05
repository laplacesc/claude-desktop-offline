use claude_core::error::StructuredError;
use claude_core::platform::{
    DeploymentStepEvent, InstallRequest, InstallResult, UninstallRequest, UninstallResult,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum WorkerCommand {
    Install { request: InstallRequest },
    Uninstall { request: UninstallRequest },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkerMessage {
    Event { event: DeploymentStepEvent },
    InstallDone {
        exit_code: i32,
        result: Option<InstallResult>,
        error: Option<StructuredError>,
    },
    UninstallDone {
        exit_code: i32,
        result: Option<UninstallResult>,
        error: Option<StructuredError>,
    },
}

/// Reconciles the elevated child process exit code against the NDJSON completion
/// payload received over the named pipe.
pub fn reconcile_worker_outcome<T>(
    process_exit: Option<i32>,
    payload_exit: Option<i32>,
    result: Option<T>,
    error: Option<StructuredError>,
) -> Result<T, StructuredError> {
    if let Some(err) = error {
        return Err(err);
    }

    match (process_exit, payload_exit, result) {
        (Some(0) | None, Some(0), Some(val)) => Ok(val),
        (Some(code), _, _) if code != 0 => Err(StructuredError {
            code: "ELEVATED_WORKER_FAILED".to_string(),
            message: format!("Elevated worker exited unexpectedly with code {code}"),
            hint: Some(
                "Retry the elevated action and accept the Windows UAC prompt, or check log/*.log."
                    .to_string(),
            ),
            hresult: None,
        }),
        (_, Some(code), _) if code != 0 => Err(StructuredError {
            code: "ELEVATED_WORKER_FAILED".to_string(),
            message: format!("Elevated worker reported failure exit code {code}"),
            hint: Some("Inspect log/*.log for detailed step diagnostics.".to_string()),
            hresult: None,
        }),
        _ => Err(StructuredError {
            code: "ELEVATED_PIPE_BROKEN".to_string(),
            message: "Elevated worker terminated before sending a completion result".to_string(),
            hint: Some("Ensure antivirus or UAC did not interrupt the elevated helper.".to_string()),
            hresult: None,
        }),
    }
}
