use crate::protocol::WorkerCommand;
use claude_core::constants::APP_PIPE_PREFIX;
use claude_core::error::AppError;
use claude_core::platform::DeploymentStepEvent;
use claude_core::portable::PortablePaths;
use uuid::Uuid;

/// Unique per-run named pipe for the elevated worker.
pub fn make_pipe_name() -> String {
    format!("{APP_PIPE_PREFIX}{}", Uuid::new_v4())
}

/// SDDL granting pipe access to SYSTEM, Built-in Administrators and `user_sid` only.
/// An empty or malformed SID would yield an invalid (or broader) ACE, so it is rejected.
pub fn pipe_access_sddl(user_sid: &str) -> Result<String, AppError> {
    let well_formed = user_sid.len() > 2
        && user_sid.as_bytes()[..2].eq_ignore_ascii_case(b"S-")
        && user_sid.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if !well_formed {
        return Err(AppError::Other(format!(
            "Cannot restrict the elevated worker pipe: invalid current user SID '{user_sid}'"
        )));
    }
    Ok(format!("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;{user_sid})"))
}

#[cfg(windows)]
mod win_impl {
    use crate::protocol::{WorkerMessage, reconcile_worker_outcome};
    use super::*;
    use std::fs::OpenOptions;
    use std::io::{BufRead, BufReader, Write};
    use std::os::windows::io::FromRawHandle;
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, HLOCAL, LocalFree,
    };
    use windows::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
    use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, INFINITE, WaitForSingleObject,
    };
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{PCWSTR, w};

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn run_elevated_worker(
        command: &WorkerCommand,
        on_event: &mut dyn FnMut(DeploymentStepEvent),
    ) -> Result<serde_json::Value, AppError> {
        let exe_path = std::env::current_exe()?;
        let (_, user_sid) = crate::native::query_current_process_identity()?;
        // Restrict pipe access to SYSTEM, Built-in Administrators, and the originating user SID
        let sddl = pipe_access_sddl(&user_sid)?;
        let pipe_name = make_pipe_name();
        let pipe_w = to_wide_null(&pipe_name);
        let sddl_w = to_wide_null(&sddl);
        let mut p_sd = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl_w.as_ptr()),
                1, // SDDL_REVISION_1
                &mut p_sd,
                None,
            )
            .map_err(|e| AppError::Other(format!("Security descriptor build failed: {e}")))?;
        }

        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: p_sd.0,
            bInheritHandle: false.into(),
        };

        let pipe_handle: HANDLE = unsafe {
            CreateNamedPipeW(
                PCWSTR(pipe_w.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                65536,
                65536,
                0,
                Some(&sa),
            )
        };

        unsafe {
            let _ = LocalFree(HLOCAL(p_sd.0));
        }

        if pipe_handle.is_invalid() {
            return Err(AppError::Other(
                "Failed to create elevated worker named pipe".to_string(),
            ));
        }

        let exe_str = exe_path.to_string_lossy().to_string();
        let params = format!("--elevated-worker \"{pipe_name}\" --expected-sid \"{user_sid}\"");
        let exe_w = to_wide_null(&exe_str);
        let params_w = to_wide_null(&params);
        let dir_str = exe_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let dir_w = to_wide_null(&dir_str);

        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(exe_w.as_ptr()),
            lpParameters: PCWSTR(params_w.as_ptr()),
            lpDirectory: PCWSTR(dir_w.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };

        if unsafe { ShellExecuteExW(&mut sei) }.is_err() {
            unsafe {
                let _ = CloseHandle(pipe_handle);
            }
            return Err(AppError::ElevationRequired {
                reason: "UAC elevation was cancelled or failed".to_string(),
            });
        }

        if unsafe { ConnectNamedPipe(pipe_handle, None) }.is_err() {
            let last = unsafe { GetLastError() };
            if last != ERROR_PIPE_CONNECTED {
                unsafe {
                    let _ = CloseHandle(pipe_handle);
                    if !sei.hProcess.is_invalid() {
                        let _ = CloseHandle(sei.hProcess);
                    }
                }
                return Err(AppError::Other(
                    "Elevated worker failed to connect to named pipe".to_string(),
                ));
            }
        }

        let mut file = unsafe { std::fs::File::from_raw_handle(pipe_handle.0) };
        let payload = serde_json::to_string(command).map_err(|e| AppError::Other(e.to_string()))?;
        file.write_all(payload.as_bytes())?;
        file.write_all(b"\n")?;
        file.flush()?;

        let mut reader = BufReader::new(file);
        let mut final_msg: Option<WorkerMessage> = None;
        let mut line = String::new();
        while reader.read_line(&mut line)? > 0 {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                if let Ok(msg) = serde_json::from_str::<WorkerMessage>(trimmed) {
                    match &msg {
                        WorkerMessage::Event { event } => on_event(event.clone()),
                        WorkerMessage::InstallDone { .. } | WorkerMessage::UninstallDone { .. } => {
                            final_msg = Some(msg);
                            break;
                        }
                    }
                }
            }
            line.clear();
        }

        let proc_exit = if !sei.hProcess.is_invalid() {
            unsafe {
                WaitForSingleObject(sei.hProcess, INFINITE);
                let mut code = 0u32;
                let got = GetExitCodeProcess(sei.hProcess, &mut code).is_ok();
                let _ = CloseHandle(sei.hProcess);
                if got { Some(code as i32) } else { None }
            }
        } else {
            None
        };

        match final_msg {
            Some(WorkerMessage::InstallDone {
                exit_code,
                result,
                error,
            }) => {
                let json_val = result.map(|r| serde_json::to_value(r).unwrap());
                reconcile_worker_outcome(proc_exit, Some(exit_code), json_val, error)
                    .map_err(AppError::from)
            }
            Some(WorkerMessage::UninstallDone {
                exit_code,
                result,
                error,
            }) => {
                let json_val = result.map(|r| serde_json::to_value(r).unwrap());
                reconcile_worker_outcome(proc_exit, Some(exit_code), json_val, error)
                    .map_err(AppError::from)
            }
            _ => {
                reconcile_worker_outcome::<serde_json::Value>(proc_exit, None, None, None)
                    .map_err(AppError::from)?;
                unreachable!()
            }
        }
    }

    pub fn serve_elevated_worker(
        pipe_name: &str,
        expected_sid: &str,
        paths: &PortablePaths,
    ) -> i32 {
        let Ok((is_elevated, actual_sid)) = crate::native::query_current_process_identity() else {
            return 1;
        };
        if !is_elevated || expected_sid.is_empty() || !actual_sid.eq_ignore_ascii_case(expected_sid) {
            return 5; // ERROR_ACCESS_DENIED / SID mismatch
        }

        let Ok(mut pipe) = OpenOptions::new().read(true).write(true).open(pipe_name) else {
            return 2;
        };
        let Ok(cloned) = pipe.try_clone() else {
            return 2;
        };
        let mut reader = BufReader::new(cloned);
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return 3;
        }
        let Ok(cmd) = serde_json::from_str::<WorkerCommand>(line.trim()) else {
            return 4;
        };

        let adapter = crate::native::WindowsPlatform;
        match cmd {
            WorkerCommand::Install { request } => {
                let lang = request.lang;
                let res = claude_core::platform::execute_install(&adapter, paths, &request, &mut |ev| {
                    let msg = WorkerMessage::Event { event: ev };
                    if let Ok(s) = serde_json::to_string(&msg) {
                        let _ = pipe.write_all(s.as_bytes());
                        let _ = pipe.write_all(b"\n");
                        let _ = pipe.flush();
                    }
                });
                let (code, msg) = match res {
                    Ok(r) => (
                        0,
                        WorkerMessage::InstallDone {
                            exit_code: 0,
                            result: Some(r),
                            error: None,
                        },
                    ),
                    Err(e) => (
                        1,
                        WorkerMessage::InstallDone {
                            exit_code: 1,
                            result: None,
                            error: Some(e.to_structured(lang)),
                        },
                    ),
                };
                if let Ok(s) = serde_json::to_string(&msg) {
                    let _ = pipe.write_all(s.as_bytes());
                    let _ = pipe.write_all(b"\n");
                    let _ = pipe.flush();
                }
                code
            }
            WorkerCommand::Uninstall { request } => {
                let lang = request.lang;
                let res =
                    claude_core::platform::execute_uninstall(&adapter, paths, &request, &mut |ev| {
                        let msg = WorkerMessage::Event { event: ev };
                        if let Ok(s) = serde_json::to_string(&msg) {
                            let _ = pipe.write_all(s.as_bytes());
                            let _ = pipe.write_all(b"\n");
                            let _ = pipe.flush();
                        }
                    });
                let (code, msg) = match res {
                    Ok(r) => (
                        0,
                        WorkerMessage::UninstallDone {
                            exit_code: 0,
                            result: Some(r),
                            error: None,
                        },
                    ),
                    Err(e) => (
                        1,
                        WorkerMessage::UninstallDone {
                            exit_code: 1,
                            result: None,
                            error: Some(e.to_structured(lang)),
                        },
                    ),
                };
                if let Ok(s) = serde_json::to_string(&msg) {
                    let _ = pipe.write_all(s.as_bytes());
                    let _ = pipe.write_all(b"\n");
                    let _ = pipe.flush();
                }
                code
            }
        }
    }
}

#[cfg(windows)]
pub use win_impl::{run_elevated_worker, serve_elevated_worker};

#[cfg(not(windows))]
pub fn run_elevated_worker(
    _command: &WorkerCommand,
    _on_event: &mut dyn FnMut(DeploymentStepEvent),
) -> Result<serde_json::Value, AppError> {
    Err(AppError::UnsupportedOs { build: 0 })
}

#[cfg(not(windows))]
pub fn serve_elevated_worker(
    _pipe_name: &str,
    _expected_sid: &str,
    _paths: &PortablePaths,
) -> i32 {
    1
}
