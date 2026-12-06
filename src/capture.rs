// SPDX-License-Identifier: GPL-2.0-or-later
//! A live capture, through Wireshark's dumpcap: it writes a temporary pcapng file that the
//! store reads again every second while it runs.

use crate::tshark::Tools;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub iface: String,
    /// A capture filter (BPF).
    pub filter: String,
    pub promisc: bool,
    pub max_packets: Option<u64>,
    pub duration: Option<f64>,
}

pub struct Capture {
    pub opts: Options,
    pub started: Instant,
    pub file: PathBuf,
    child: Arc<Mutex<Option<Child>>>,
    running: Arc<AtomicBool>,
}

impl Capture {
    pub fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(mut c) = self.child.lock().unwrap_or_else(|e| e.into_inner()).take() {
            #[cfg(unix)]
            {
                // SIGINT lets dumpcap close the file properly.
                let _ = Command::new("kill").arg("-INT").arg(c.id().to_string()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                for _ in 0..30 {
                    if let Ok(Some(_)) = c.try_wait() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Start dumpcap on `opts.iface`; the store is reloaded from the file as packets arrive.
pub fn start(tools: &Tools, opts: Options, store: Arc<Mutex<crate::state::Store>>, wake: Arc<dyn Fn() + Send + Sync>) -> Result<Capture, String> {
    let dumpcap = tools.dumpcap.clone().ok_or(crate::t!("Non trovo dumpcap accanto a tshark: serve per catturare dal vivo.", "I cannot find dumpcap next to tshark: it is needed to capture live."))?;
    let file = std::env::temp_dir().join(format!("wire-orchestrator-live-{}-{}.pcapng", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)));
    let mut cmd = Command::new(&dumpcap);
    cmd.arg("-i").arg(&opts.iface).arg("-w").arg(&file).arg("-q");
    if !opts.promisc {
        cmd.arg("-p");
    }
    if !opts.filter.trim().is_empty() {
        cmd.arg("-f").arg(opts.filter.trim());
    }
    if let Some(d) = opts.duration.filter(|d| *d > 0.0) {
        cmd.arg("-a").arg(format!("duration:{}", d.ceil() as u64));
    }
    if let Some(n) = opts.max_packets.filter(|n| *n > 0) {
        cmd.arg("-c").arg(n.to_string());
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("dumpcap non parte: {e}"))?;
    let stderr = child.stderr.take();
    let running = Arc::new(AtomicBool::new(true));
    let child = Arc::new(Mutex::new(Some(child)));
    // A failure in the first moment (no permission, wrong interface) is reported at once.
    std::thread::sleep(Duration::from_millis(600));
    if let Ok(Some(status)) = child.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(|c| c.try_wait()).unwrap_or(Ok(None)) {
        let mut err = String::new();
        if let Some(mut e) = stderr {
            use std::io::Read;
            let _ = e.read_to_string(&mut err);
        }
        running.store(false, Ordering::Relaxed);
        let err = crate::tshark::clean_stderr(&err);
        return Err(if err.is_empty() { crate::tf!("dumpcap si è fermato subito ({status}).", "dumpcap stopped at once ({status}).") } else { format!("dumpcap non riesce a catturare: {}", err.lines().last().unwrap_or("").trim()) });
    }
    let cap = Capture { opts: opts.clone(), started: Instant::now(), file: file.clone(), child: child.clone(), running: running.clone() };
    // The reader: new packets every second, until dumpcap ends or the capture is stopped.
    let tools = tools.clone();
    std::thread::spawn(move || {
        if let Some(mut e) = stderr {
            std::thread::spawn(move || {
                use std::io::Read;
                let mut sink = String::new();
                let _ = e.read_to_string(&mut sink);
            });
        }
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            if !running.load(Ordering::Relaxed) {
                break;
            }
            let ended = child.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(|c| matches!(c.try_wait(), Ok(Some(_)))).unwrap_or(true);
            if let Ok(rows) = tools.load_rows(&file) {
                let mut st = store.lock().unwrap_or_else(|e| e.into_inner());
                if st.file.as_deref() == Some(file.as_path()) {
                    let filtered = st.filter.clone();
                    st.rows = rows;
                    if filtered.is_none() {
                        st.displayed = st.rows.iter().map(|r| r.n).collect();
                    }
                    st.generation += 1;
                }
            }
            wake();
            if ended {
                running.store(false, Ordering::Relaxed);
                let mut st = store.lock().unwrap_or_else(|e| e.into_inner());
                if st.file.as_deref() == Some(file.as_path()) {
                    st.capturing = false;
                    st.capture_note = crate::t!("La cattura si è fermata da sola.", "The capture stopped by itself.").into();
                    st.generation += 1;
                }
                drop(st);
                wake();
                break;
            }
        }
    });
    Ok(cap)
}

/// Sleep until `go` is false or `max` has passed.
pub fn sleep_while(go: impl Fn() -> bool, max: Duration) {
    let start = Instant::now();
    while go() && start.elapsed() < max {
        std::thread::sleep(Duration::from_millis(200));
    }
}
