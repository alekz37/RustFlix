use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use chrono::Local;
use crossbeam_channel::{unbounded, Receiver, Sender};

use crate::models::video::CommandSpec;
use crate::path_utils::sanitize_filename_segment;
use crate::platform::{resume_process, set_process_priority, suspend_process, ProcessPriority};
use crate::time::time_to_number;

#[derive(Debug, Clone, Default)]
pub struct ProgressMetrics {
    pub frame: Option<u64>,
    pub fps: Option<f64>,
    pub time_secs: Option<f64>,
    pub bitrate_kbps: Option<f64>,
    pub speed: Option<f64>,
    pub percent: Option<f32>,
    pub eta_secs: Option<f64>,
    pub estimated_size_mb: Option<f64>,
}

/// Read bytes from `reader`, splitting on BOTH `\n` and `\r` (coalescing `\r\n`),
/// converting each line with `String::from_utf8_lossy` so invalid UTF-8 never stops log reading.
pub fn read_lossy_lines<R: Read>(mut reader: R, mut on_line: impl FnMut(String)) {
    let mut buf = [0u8; 4096];
    let mut line_buf: Vec<u8> = Vec::with_capacity(256);
    let mut last_was_cr = false;

    loop {
        match reader.read(&mut buf) {
            Ok(0) => {
                if !line_buf.is_empty() {
                    on_line(String::from_utf8_lossy(&line_buf).into_owned());
                }
                break;
            }
            Ok(n) => {
                for &b in &buf[..n] {
                    if b == b'\r' {
                        on_line(String::from_utf8_lossy(&line_buf).into_owned());
                        line_buf.clear();
                        last_was_cr = true;
                    } else if b == b'\n' {
                        if last_was_cr {
                            last_was_cr = false;
                            continue;
                        }
                        on_line(String::from_utf8_lossy(&line_buf).into_owned());
                        line_buf.clear();
                    } else {
                        last_was_cr = false;
                        line_buf.push(b);
                    }
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => {
                if !line_buf.is_empty() {
                    on_line(String::from_utf8_lossy(&line_buf).into_owned());
                }
                break;
            }
        }
    }
}

/// Parse an FFmpeg progress status line (`frame= ... fps= ... time=00:01:23.45 bitrate= 5000kbits/s speed= 2.1x`)
/// or a Rigaya (`NVEncC`/`QSVEncC`/`VCEEncC`) status line
/// (`[45.2%] 1234 frames: 312.50 fps, 4500 kb/s, remain 0:00:12, est out size 123.4MB`).
pub fn parse_ffmpeg_progress(line: &str, total_duration_secs: f64) -> Option<ProgressMetrics> {
    let trimmed = line.trim();
    if trimmed.starts_with('[') {
        if let Some(m) = parse_rigaya_progress(trimmed) {
            return Some(m);
        }
    }
    if !trimmed.starts_with("frame=") {
        return None;
    }

    let mut metrics = ProgressMetrics::default();
    let mut parts = trimmed.split_whitespace().peekable();
    while let Some(token) = parts.next() {
        let (key, val) = if let Some((k, v)) = token.split_once('=') {
            if v.is_empty() {
                match parts.next() {
                    Some(next) => (k, next),
                    None => break,
                }
            } else {
                (k, v)
            }
        } else {
            continue;
        };
        match key {
            "frame" => metrics.frame = val.parse().ok(),
            "fps" => metrics.fps = val.parse().ok(),
            "time" => {
                if val != "N/A" {
                    metrics.time_secs = time_to_number(val).ok();
                }
            }
            "bitrate" => {
                if let Some(num) = val.strip_suffix("kbits/s") {
                    metrics.bitrate_kbps = num.parse().ok();
                } else if let Some(num) = val.strip_suffix('k') {
                    metrics.bitrate_kbps = num.parse().ok();
                }
            }
            "speed" => {
                let clean = val.trim_end_matches('x');
                if clean != "N/A" {
                    metrics.speed = clean.parse().ok();
                }
            }
            _ => {}
        }
    }

    if total_duration_secs > 0.0 {
        if let Some(t) = metrics.time_secs {
            metrics.percent = Some(((t / total_duration_secs) * 100.0).clamp(0.0, 100.0) as f32);
            if let Some(speed) = metrics.speed {
                if speed > 0.0001 {
                    let rem = (total_duration_secs - t).max(0.0);
                    metrics.eta_secs = Some(rem / speed);
                }
            }
        }
        if let Some(kbps) = metrics.bitrate_kbps {
            metrics.estimated_size_mb = Some((total_duration_secs * kbps) / 8000.0);
        }
    }

    Some(metrics)
}

/// Parse a Rigaya encoder (`NVEncC`/`QSVEncC`/`VCEEncC`) progress line such as:
/// `[45.2%] 1234 frames: 312.50 fps, 4500 kb/s, remain 0:00:12, est out size 123.4MB`
pub fn parse_rigaya_progress(line: &str) -> Option<ProgressMetrics> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix('[')?;
    let (pct_str, after_pct) = rest.split_once("%]")?;
    let percent: f32 = pct_str.trim().parse().ok()?;

    let mut metrics = ProgressMetrics {
        percent: Some(percent.clamp(0.0, 100.0)),
        ..ProgressMetrics::default()
    };

    let after_pct = after_pct.trim();
    if let Some((frames_part, details)) = after_pct.split_once("frames:") {
        metrics.frame = frames_part.trim().parse().ok();
        for seg in details.split(',').map(str::trim) {
            if let Some(fps_str) = seg.strip_suffix("fps") {
                metrics.fps = fps_str.trim().parse().ok();
            } else if let Some(kb_str) = seg.strip_suffix("kb/s") {
                metrics.bitrate_kbps = kb_str.trim().parse().ok();
            } else if let Some(rem_str) = seg.strip_prefix("remain ") {
                metrics.eta_secs = time_to_number(rem_str.trim()).ok();
            } else if let Some(sz_str) = seg.strip_prefix("est out size ") {
                let sz = sz_str.trim();
                if let Some(mb_str) = sz.strip_suffix("MB") {
                    metrics.estimated_size_mb = mb_str.trim().parse().ok();
                } else if let Some(gb_str) = sz.strip_suffix("GB") {
                    metrics.estimated_size_mb =
                        gb_str.trim().parse::<f64>().ok().map(|g| g * 1024.0);
                }
            }
        }
    }

    Some(metrics)
}

pub fn line_indicates_ffmpeg_error(line: &str) -> bool {
    const ERROR_MARKERS: &[&str] = &[
        "Conversion failed!",
        "Error during output",
        "Error parsing global options",
        "Device creation failed",
        "Error reinitializing filters",
        "Could not open encoder",
        "No NVENC capable devices found",
        "Cannot load nvcuda.dll",
        "Function not implemented",
        "Error opening input",
        "Error opening output",
        "Invalid argument",
    ];
    ERROR_MARKERS.iter().any(|m| line.contains(m))
}

#[derive(Debug, Clone)]
pub struct ExecuteRequest {
    pub video_uuid: String,
    pub command: CommandSpec,
    pub work_dir: PathBuf,
    pub log_name: String,
    pub total_duration_secs: f64,
}

#[derive(Debug, Clone)]
pub enum WorkerCommand {
    Execute(ExecuteRequest),
    Cancel,
    Pause,
    Resume,
    CancelJob(String),
    PauseJob(String),
    ResumeJob(String),
    SetConcurrency(usize),
    SetPriority(ProcessPriority),
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum WorkerEvent {
    Started {
        video_uuid: String,
        command_uuid: String,
    },
    LogLine {
        video_uuid: String,
        line: String,
    },
    Progress {
        video_uuid: String,
        metrics: ProgressMetrics,
    },
    Complete {
        video_uuid: String,
        command_uuid: String,
    },
    Error {
        video_uuid: String,
        command_uuid: String,
        message: String,
    },
    Cancelled {
        video_uuid: String,
        command_uuid: String,
    },
}

pub struct EncodingWorker {
    tx: Sender<WorkerCommand>,
    rx: Receiver<WorkerEvent>,
    handle: Option<thread::JoinHandle<()>>,
}

impl EncodingWorker {
    pub fn spawn(log_dir: PathBuf) -> Self {
        let (cmd_tx, cmd_rx) = unbounded::<WorkerCommand>();
        let (evt_tx, evt_rx) = unbounded::<WorkerEvent>();

        let handle = thread::Builder::new()
            .name("rustflix-worker".to_string())
            .spawn(move || worker_loop(log_dir, cmd_rx, evt_tx))
            .unwrap_or_else(|_| thread::spawn(|| {}));

        Self {
            tx: cmd_tx,
            rx: evt_rx,
            handle: Some(handle),
        }
    }

    pub fn shutdown_and_wait(&mut self) {
        let _ = self.tx.send(WorkerCommand::Shutdown);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }

    pub fn send(&self, cmd: WorkerCommand) -> bool {
        self.tx.send(cmd).is_ok()
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.rx.try_recv().ok()
    }

    pub fn receiver(&self) -> &Receiver<WorkerEvent> {
        &self.rx
    }
}

impl Drop for EncodingWorker {
    fn drop(&mut self) {
        self.shutdown_and_wait();
    }
}

fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
    }
}

struct ActiveJob {
    video_uuid: String,
    command_uuid: String,
    upstream_child: Option<Arc<Mutex<Child>>>,
    upstream_pid: Option<u32>,
    child: Arc<Mutex<Child>>,
    pid: u32,
    error_detected: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    upstream_stderr_thread: Option<thread::JoinHandle<()>>,
    stdout_thread: Option<thread::JoinHandle<()>>,
    stderr_thread: Option<thread::JoinHandle<()>>,
}

impl ActiveJob {
    fn kill_all(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.resume_all();
        if let Some(pid) = self.upstream_pid {
            kill_process_tree(pid);
        }
        kill_process_tree(self.pid);
        if let Some(ref up) = self.upstream_child {
            if let Ok(mut c) = up.lock() {
                let _ = c.kill();
            }
        }
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
        }
    }

    fn kill_and_wait_all(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.resume_all();
        if let Some(pid) = self.upstream_pid {
            kill_process_tree(pid);
        }
        kill_process_tree(self.pid);
        if let Some(ref up) = self.upstream_child {
            if let Ok(mut c) = up.lock() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    fn pause_all(&self) {
        if let Some(pid) = self.upstream_pid {
            suspend_process(pid);
        }
        suspend_process(self.pid);
    }

    fn resume_all(&self) {
        if let Some(pid) = self.upstream_pid {
            resume_process(pid);
        }
        resume_process(self.pid);
    }

    fn set_priority_all(&self, priority: ProcessPriority) {
        if let Some(pid) = self.upstream_pid {
            set_process_priority(pid, priority);
        }
        set_process_priority(self.pid, priority);
    }

    fn join_threads(&mut self) {
        if let Some(t) = self.upstream_stderr_thread.take() {
            let _ = t.join();
        }
        if let Some(t) = self.stdout_thread.take() {
            let _ = t.join();
        }
        if let Some(t) = self.stderr_thread.take() {
            let _ = t.join();
        }
    }
}

fn write_log_line(log_writer: &Option<Arc<Mutex<File>>>, line: &str) {
    if let Some(ref lw) = log_writer {
        if let Ok(mut f) = lw.lock() {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
    }
}

fn worker_loop(log_dir: PathBuf, cmd_rx: Receiver<WorkerCommand>, evt_tx: Sender<WorkerEvent>) {
    let mut active_jobs: Vec<ActiveJob> = Vec::new();
    let mut pending_jobs: VecDeque<ExecuteRequest> = VecDeque::new();
    let mut max_concurrent: usize = 1;
    let mut priority = ProcessPriority::Normal;

    loop {
        // Reap finished jobs.
        let mut idx = 0;
        while idx < active_jobs.len() {
            let downstream_status = match active_jobs[idx].child.lock() {
                Ok(mut c) => c.try_wait().ok().flatten(),
                Err(_) => None,
            };
            if let Some(status) = downstream_status {
                let mut job = active_jobs.remove(idx);
                let upstream_status = if let Some(ref up) = job.upstream_child {
                    match up.lock() {
                        Ok(mut c) => c.try_wait().ok().flatten().or_else(|| c.wait().ok()),
                        Err(_) => None,
                    }
                } else {
                    None
                };
                job.join_threads();

                let cancelled = job.cancelled.load(Ordering::SeqCst);
                let err_flag = job.error_detected.load(Ordering::SeqCst);
                let upstream_failed = upstream_status.is_some_and(|s| !s.success());
                let vid = job.video_uuid.clone();
                let cid = job.command_uuid.clone();

                if cancelled {
                    let _ = evt_tx.send(WorkerEvent::Cancelled {
                        video_uuid: vid,
                        command_uuid: cid,
                    });
                } else if err_flag || !status.success() || upstream_failed {
                    let msg = if upstream_failed && status.success() {
                        format!("Upstream piped process exited with status {:?}", upstream_status)
                    } else {
                        format!("Process exited with status {status}")
                    };
                    let _ = evt_tx.send(WorkerEvent::Error {
                        video_uuid: vid,
                        command_uuid: cid,
                        message: msg,
                    });
                } else {
                    let _ = evt_tx.send(WorkerEvent::Complete {
                        video_uuid: vid,
                        command_uuid: cid,
                    });
                }
            } else {
                idx += 1;
            }
        }

        // Dispatch pending jobs while slots are available.
        while active_jobs.len() < max_concurrent {
            let Some(req) = pending_jobs.pop_front() else {
                break;
            };
            match spawn_job(req, &log_dir, priority, &evt_tx) {
                Ok(job) => active_jobs.push(job),
                Err((vid, cid, msg)) => {
                    let _ = evt_tx.send(WorkerEvent::Error {
                        video_uuid: vid,
                        command_uuid: cid,
                        message: msg,
                    });
                }
            }
        }

        match cmd_rx.recv_timeout(Duration::from_millis(50)) {
            Ok(WorkerCommand::Execute(req)) => {
                if active_jobs.len() < max_concurrent {
                    match spawn_job(req, &log_dir, priority, &evt_tx) {
                        Ok(job) => active_jobs.push(job),
                        Err((vid, cid, msg)) => {
                            let _ = evt_tx.send(WorkerEvent::Error {
                                video_uuid: vid,
                                command_uuid: cid,
                                message: msg,
                            });
                        }
                    }
                } else {
                    pending_jobs.push_back(req);
                }
            }
            Ok(WorkerCommand::Cancel) => {
                for job in &active_jobs {
                    job.kill_all();
                }
                while let Some(req) = pending_jobs.pop_front() {
                    let _ = evt_tx.send(WorkerEvent::Cancelled {
                        video_uuid: req.video_uuid,
                        command_uuid: req.command.uuid,
                    });
                }
            }
            Ok(WorkerCommand::CancelJob(vid)) => {
                for job in &active_jobs {
                    if job.video_uuid == vid {
                        job.kill_all();
                    }
                }
                let mut kept = VecDeque::new();
                while let Some(req) = pending_jobs.pop_front() {
                    if req.video_uuid == vid {
                        let _ = evt_tx.send(WorkerEvent::Cancelled {
                            video_uuid: req.video_uuid,
                            command_uuid: req.command.uuid,
                        });
                    } else {
                        kept.push_back(req);
                    }
                }
                pending_jobs = kept;
            }
            Ok(WorkerCommand::Pause) => {
                for job in &active_jobs {
                    job.pause_all();
                }
            }
            Ok(WorkerCommand::PauseJob(vid)) => {
                for job in &active_jobs {
                    if job.video_uuid == vid {
                        job.pause_all();
                    }
                }
            }
            Ok(WorkerCommand::Resume) => {
                for job in &active_jobs {
                    job.resume_all();
                }
            }
            Ok(WorkerCommand::ResumeJob(vid)) => {
                for job in &active_jobs {
                    if job.video_uuid == vid {
                        job.resume_all();
                    }
                }
            }
            Ok(WorkerCommand::SetConcurrency(n)) => {
                max_concurrent = n.clamp(1, 4);
            }
            Ok(WorkerCommand::SetPriority(p)) => {
                priority = p;
                for job in &active_jobs {
                    job.set_priority_all(p);
                }
            }
            Ok(WorkerCommand::Shutdown) => {
                pending_jobs.clear();
                for job in &mut active_jobs {
                    job.kill_and_wait_all();
                    job.join_threads();
                }
                active_jobs.clear();
                return;
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                pending_jobs.clear();
                for job in &mut active_jobs {
                    job.kill_and_wait_all();
                    job.join_threads();
                }
                active_jobs.clear();
                return;
            }
        }
    }
}

fn spawn_reader_thread<R: Read + Send + 'static>(
    reader: R,
    tx: Sender<WorkerEvent>,
    vid: String,
    lw: Option<Arc<Mutex<File>>>,
    err_flag: Option<Arc<AtomicBool>>,
    dur: f64,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        read_lossy_lines(reader, |line| {
            write_log_line(&lw, &line);
            if let Some(ref flag) = err_flag {
                if line_indicates_ffmpeg_error(&line) {
                    flag.store(true, Ordering::SeqCst);
                }
            }
            if let Some(metrics) = parse_ffmpeg_progress(&line, dur) {
                let _ = tx.send(WorkerEvent::Progress {
                    video_uuid: vid.clone(),
                    metrics,
                });
            }
            let _ = tx.send(WorkerEvent::LogLine {
                video_uuid: vid.clone(),
                line,
            });
        });
    })
}

fn record_spawn_error(
    log_writer: &Option<Arc<Mutex<File>>>,
    evt_tx: &Sender<WorkerEvent>,
    video_uuid: &str,
    msg: &str,
) {
    let err_line = format!("[ERROR] {msg}");
    write_log_line(log_writer, &err_line);
    let _ = evt_tx.send(WorkerEvent::LogLine {
        video_uuid: video_uuid.to_string(),
        line: err_line,
    });
}

#[allow(clippy::type_complexity)]
fn spawn_job(
    req: ExecuteRequest,
    log_dir: &PathBuf,
    priority: ProcessPriority,
    evt_tx: &Sender<WorkerEvent>,
) -> std::result::Result<ActiveJob, (String, String, String)> {
    let _ = fs::create_dir_all(&req.work_dir);
    let _ = fs::create_dir_all(log_dir);
    let safe_name =
        sanitize_filename_segment(&req.log_name.chars().take(64).collect::<String>(), "-");
    let ts = Local::now().format("%Y-%m-%dT%H.%M.%S%.3f");
    let log_file_path = log_dir.join(format!("flix_conversion_{safe_name}_{ts}.log"));
    let log_writer = File::create(&log_file_path)
        .ok()
        .map(|f| Arc::new(Mutex::new(f)));

    let cmd_line = format!("[CMD] {}", req.command.to_display_string());
    let log_line = format!("[LOG] {}", log_file_path.display());
    write_log_line(&log_writer, &cmd_line);
    write_log_line(&log_writer, &log_line);
    let _ = evt_tx.send(WorkerEvent::LogLine {
        video_uuid: req.video_uuid.clone(),
        line: cmd_line,
    });
    let _ = evt_tx.send(WorkerEvent::LogLine {
        video_uuid: req.video_uuid.clone(),
        line: log_line,
    });

    let Some((exe, args)) = req.command.args.split_first() else {
        let msg = "Command arguments list is empty".to_string();
        record_spawn_error(&log_writer, evt_tx, &req.video_uuid, &msg);
        return Err((req.video_uuid, req.command.uuid, msg));
    };

    let error_detected = Arc::new(AtomicBool::new(false));
    let cancelled = Arc::new(AtomicBool::new(false));

    let pipe_target = req
        .command
        .pipe_to
        .as_ref()
        .filter(|v| !v.is_empty())
        .cloned();

    let (upstream_child, upstream_pid, upstream_stderr_thread, mut child) =
        if let Some(pipe_args) = pipe_target {
            let Some((down_exe, down_args)) = pipe_args.split_first() else {
                let msg = "Piped command arguments list is empty".to_string();
                record_spawn_error(&log_writer, evt_tx, &req.video_uuid, &msg);
                return Err((req.video_uuid, req.command.uuid, msg));
            };

            let mut up_cmd = Command::new(exe);
            up_cmd
                .args(args)
                .current_dir(&req.work_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                up_cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let mut up = up_cmd.spawn().map_err(|e| {
                let msg = format!("Failed to start '{exe}': {e}");
                record_spawn_error(&log_writer, evt_tx, &req.video_uuid, &msg);
                (req.video_uuid.clone(), req.command.uuid.clone(), msg)
            })?;
            let up_pid = up.id();
            set_process_priority(up_pid, priority);

            let Some(up_stdout) = up.stdout.take() else {
                let _ = up.kill();
                let _ = up.wait();
                let msg = format!("Failed to capture stdout pipe from '{exe}'");
                record_spawn_error(&log_writer, evt_tx, &req.video_uuid, &msg);
                return Err((req.video_uuid, req.command.uuid, msg));
            };
            let up_stderr = up.stderr.take();

            let mut down_cmd = Command::new(down_exe);
            down_cmd
                .args(down_args)
                .current_dir(&req.work_dir)
                .stdin(Stdio::from(up_stdout))
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                down_cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let down = match down_cmd.spawn() {
                Ok(d) => d,
                Err(e) => {
                    let _ = up.kill();
                    let _ = up.wait();
                    let msg = format!("Failed to start piped command '{down_exe}': {e}");
                    record_spawn_error(&log_writer, evt_tx, &req.video_uuid, &msg);
                    return Err((req.video_uuid, req.command.uuid, msg));
                }
            };

            let up_err_thread = up_stderr.map(|err| {
                spawn_reader_thread(
                    err,
                    evt_tx.clone(),
                    req.video_uuid.clone(),
                    log_writer.clone(),
                    Some(error_detected.clone()),
                    req.total_duration_secs,
                )
            });

            (
                Some(Arc::new(Mutex::new(up))),
                Some(up_pid),
                up_err_thread,
                down,
            )
        } else {
            let mut cmd = Command::new(exe);
            cmd.args(args)
                .current_dir(&req.work_dir)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let c = cmd.spawn().map_err(|e| {
                let msg = format!("Failed to start '{exe}': {e}");
                record_spawn_error(&log_writer, evt_tx, &req.video_uuid, &msg);
                (req.video_uuid.clone(), req.command.uuid.clone(), msg)
            })?;
            (None, None, None, c)
        };

    let pid = child.id();
    set_process_priority(pid, priority);

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let _ = evt_tx.send(WorkerEvent::Started {
        video_uuid: req.video_uuid.clone(),
        command_uuid: req.command.uuid.clone(),
    });

    let stdout_thread = stdout.map(|out| {
        spawn_reader_thread(
            out,
            evt_tx.clone(),
            req.video_uuid.clone(),
            log_writer.clone(),
            None,
            req.total_duration_secs,
        )
    });

    let stderr_thread = stderr.map(|err| {
        spawn_reader_thread(
            err,
            evt_tx.clone(),
            req.video_uuid.clone(),
            log_writer,
            Some(error_detected.clone()),
            req.total_duration_secs,
        )
    });

    Ok(ActiveJob {
        video_uuid: req.video_uuid,
        command_uuid: req.command.uuid,
        upstream_child,
        upstream_pid,
        child: Arc::new(Mutex::new(child)),
        pid,
        error_detected,
        cancelled,
        upstream_stderr_thread,
        stdout_thread,
        stderr_thread,
    })
}
