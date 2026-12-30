use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ProcessPriority {
    Realtime,
    High,
    AboveNormal,
    #[default]
    Normal,
    BelowNormal,
    Idle,
}

impl ProcessPriority {
    pub const ALL: &'static [ProcessPriority] = &[
        ProcessPriority::Realtime,
        ProcessPriority::High,
        ProcessPriority::AboveNormal,
        ProcessPriority::Normal,
        ProcessPriority::BelowNormal,
        ProcessPriority::Idle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProcessPriority::Realtime => "Realtime",
            ProcessPriority::High => "High",
            ProcessPriority::AboveNormal => "Above Normal",
            ProcessPriority::Normal => "Normal",
            ProcessPriority::BelowNormal => "Below Normal",
            ProcessPriority::Idle => "Idle",
        }
    }
}

/// Set the OS scheduling priority for a process ID.
pub fn set_process_priority(pid: u32, priority: ProcessPriority) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS,
            BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
            NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION, REALTIME_PRIORITY_CLASS,
        };
        let class = match priority {
            ProcessPriority::Realtime => REALTIME_PRIORITY_CLASS,
            ProcessPriority::High => HIGH_PRIORITY_CLASS,
            ProcessPriority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
            ProcessPriority::Normal => NORMAL_PRIORITY_CLASS,
            ProcessPriority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
            ProcessPriority::Idle => IDLE_PRIORITY_CLASS,
        };
        unsafe {
            let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
            if handle.is_null() {
                return false;
            }
            let ok = SetPriorityClass(handle, class) != 0;
            CloseHandle(handle);
            ok
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (pid, priority);
        false
    }
}

/// Suspend all threads of a process on Windows.
pub fn suspend_process(pid: u32) -> bool {
    #[cfg(windows)]
    {
        windows_toggle_threads(pid, true)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

/// Resume all threads of a process on Windows.
pub fn resume_process(pid: u32) -> bool {
    #[cfg(windows)]
    {
        windows_toggle_threads(pid, false)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

#[cfg(windows)]
fn windows_toggle_threads(pid: u32, suspend: bool) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::Threading::{
        OpenThread, ResumeThread, SuspendThread, THREAD_SUSPEND_RESUME,
    };

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut entry: THREADENTRY32 = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut ok = false;
        if Thread32First(snapshot, &mut entry) != 0 {
            loop {
                if entry.th32OwnerProcessID == pid {
                    let th = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                    if !th.is_null() {
                        if suspend {
                            SuspendThread(th);
                        } else {
                            ResumeThread(th);
                        }
                        CloseHandle(th);
                        ok = true;
                    }
                }
                if Thread32Next(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
        ok
    }
}

/// Prevent the system from entering sleep mode while encoding.
pub fn prevent_sleep_mode() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
        };
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
    }
}

/// Allow the system to sleep normally again.
pub fn allow_sleep_mode() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
        SetThreadExecutionState(ES_CONTINUOUS);
    }
}

/// System power actions available after queue completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SystemPowerAction {
    Shutdown,
    Restart,
    Hibernate,
}

/// Execute a system power action (Shutdown, Restart, or Hibernate).
pub fn execute_power_action(action: SystemPowerAction) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("shutdown");
        match action {
            SystemPowerAction::Shutdown => {
                cmd.args(["/s", "/t", "0"]);
            }
            SystemPowerAction::Restart => {
                cmd.args(["/r", "/t", "0"]);
            }
            SystemPowerAction::Hibernate => {
                cmd.args(["/h"]);
            }
        }
        let status = cmd.status()?;
        if status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(format!(
                "shutdown command exited with {status}"
            )))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = action;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "System power actions are only implemented on Windows",
        ))
    }
}

/// Play a short completion notification sound (best-effort, non-blocking).
pub fn play_completion_sound() {
    #[cfg(windows)]
    {
        let _ = std::thread::Builder::new()
            .name("completion-sound".to_string())
            .spawn(|| {
                let mut cmd = std::process::Command::new("powershell");
                cmd.args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "[System.Media.SystemSounds]::Asterisk.Play()",
                ]);
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let _ = cmd.status();
            });
    }
    #[cfg(not(windows))]
    {
        print!("\x07");
    }
}
