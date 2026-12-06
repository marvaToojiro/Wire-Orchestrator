// SPDX-License-Identifier: GPL-2.0-or-later
//! Wireshark's own engine, through its command-line tools: tshark reads and dissects the
//! capture (rows, filters, packet trees, bytes, streams, statistics), dumpcap captures live,
//! editcap writes comments. Nothing of Wireshark's dissection is reimplemented here.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug)]
pub struct Tools {
    pub tshark: PathBuf,
    pub dumpcap: Option<PathBuf>,
    pub editcap: Option<PathBuf>,
    pub dftest: Option<PathBuf>,
    pub version: String,
}

/// One row of the packet list, as Wireshark's columns show it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub n: u32,
    pub t: f64,
    pub epoch: f64,
    pub src: String,
    pub dst: String,
    pub proto: String,
    pub len: u32,
    pub info: String,
    pub tcp_stream: Option<u32>,
    pub udp_stream: Option<u32>,
    /// 0 chat, 1 note, 2 warning, 3 error.
    pub sev: Option<u8>,
    pub comment: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Conv {
    pub a: String,
    pub b: String,
    pub ab_packets: u64,
    pub ab_bytes: u64,
    pub ba_packets: u64,
    pub ba_bytes: u64,
    pub packets: u64,
    pub bytes: u64,
    pub start: f64,
    pub duration: f64,
}

#[derive(Clone, Debug)]
pub struct Endpoint {
    pub addr: String,
    pub packets: u64,
    pub bytes: u64,
    pub tx_packets: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub rx_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct PhsRow {
    pub depth: usize,
    pub name: String,
    pub packets: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub struct ExpertRow {
    pub sev: u8,
    pub group: String,
    pub text: String,
    pub frames: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct NameRow {
    pub name: String,
    pub source: &'static str,
    pub addrs: Vec<String>,
    pub first_frame: u32,
    pub count: usize,
}

#[derive(Clone, Debug)]
pub struct Iface {
    pub name: String,
    pub friendly: String,
}

impl Iface {
    pub fn label(&self) -> String {
        if self.friendly.is_empty() { self.name.clone() } else { format!("{}: {}", self.friendly, self.name) }
    }
}

/// A line of a packet's tree: its depth, what it says, and the field's name for filters.
#[derive(Clone, Debug)]
pub struct TreeLine {
    pub depth: usize,
    pub text: String,
    pub abbr: String,
    pub pos: usize,
    pub size: usize,
    pub hidden: bool,
}

#[derive(Clone, Debug)]
pub struct Expert {
    pub sev: u8,
    pub group: String,
    pub text: String,
}

const SEP: char = '\u{1f}';
const AGG: char = '\u{1e}';

fn exe(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_owned() }
}

fn candidates(name: &str) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(p) = std::env::var_os("WIRE_TSHARK_DIR").filter(|p| !p.is_empty()) {
        v.push(PathBuf::from(p).join(exe(name)));
    }
    // Inside Wireshark the tools beside Wireshark itself come first: they are the same version
    // as the window, so what the agent reads matches what the person sees (a different tshark
    // earlier in PATH may be another series).
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        v.push(d.join(exe(name)));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            v.push(d.join(exe(name)));
        }
    }
    if cfg!(target_os = "macos") {
        v.push(PathBuf::from("/Applications/Wireshark.app/Contents/MacOS").join(name));
        if let Some(h) = std::env::var_os("HOME") {
            v.push(PathBuf::from(h).join("Applications/Wireshark.app/Contents/MacOS").join(name));
        }
        v.push(PathBuf::from("/opt/homebrew/bin").join(name));
        v.push(PathBuf::from("/usr/local/bin").join(name));
    } else if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Some(p) = std::env::var_os(var) {
                v.push(PathBuf::from(p).join("Wireshark").join(exe(name)));
            }
        }
        v.push(PathBuf::from(r"C:\Program Files\Wireshark").join(exe(name)));
    } else {
        v.push(PathBuf::from("/usr/bin").join(name));
        v.push(PathBuf::from("/usr/local/bin").join(name));
        v.push(PathBuf::from("/snap/bin").join(name));
    }
    v
}

fn find(name: &str, beside: Option<&Path>) -> Option<PathBuf> {
    if let Some(d) = beside {
        let p = d.join(exe(name));
        if p.is_file() {
            return Some(p);
        }
    }
    candidates(name).into_iter().find(|p| p.is_file())
}

/// Find Wireshark's tools: `hint` is a tshark path (or its folder) the person set.
pub fn locate(hint: Option<&Path>) -> Result<Tools, String> {
    let tshark = match hint {
        Some(h) if h.is_file() => Some(h.to_path_buf()),
        Some(h) if h.is_dir() => find("tshark", Some(h)),
        _ => None,
    }
    .or_else(|| find("tshark", None))
    .ok_or_else(|| crate::t!("Non trovo tshark: installa Wireshark (su macOS in /Applications, su Windows in Programmi, su Linux il pacchetto tshark) o indica il percorso in Preferenze › Assistente › Wireshark.", "I cannot find tshark: install Wireshark (on macOS in /Applications, on Windows in Program Files, on Linux the tshark package) or give the path in Preferences › Assistant › Wireshark.").to_owned())?;
    let dir = tshark.parent().map(Path::to_path_buf);
    let out = Command::new(&tshark).arg("--version").stdin(Stdio::null()).output().map_err(|e| crate::tf!("tshark non parte: {e}", "tshark does not start: {e}"))?;
    let version = String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").trim().to_owned();
    Ok(Tools { dumpcap: find("dumpcap", dir.as_deref()), editcap: find("editcap", dir.as_deref()), dftest: find("dftest", dir.as_deref()), tshark, version })
}

/// Lines of tshark's stderr that matter (its own warnings about other people's plugins don't).
pub fn clean_stderr(s: &str) -> String {
    s.lines().filter(|l| !l.contains("Couldn't load plugin") && !l.trim_start().starts_with("Referenced from") && !l.trim_start().starts_with("Reason:") && !l.trim().is_empty()).map(|l| l.trim_end()).collect::<Vec<_>>().join("\n")
}

pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub ok: bool,
}

/// How long one run of tshark, editcap or dftest may take (WIRE_TSHARK_TIMEOUT_S, default 180 s)
/// and how much it may write (512 MB): past either it is stopped, so a huge capture or a stuck
/// program can't hold the agent's turn (or the memory) for ever.
pub fn run_limits() -> (std::time::Duration, u64) {
    let secs = std::env::var("WIRE_TSHARK_TIMEOUT_S").ok().and_then(|s| s.trim().parse::<u64>().ok()).filter(|s| *s > 0).unwrap_or(180);
    (std::time::Duration::from_secs(secs), 512 * 1024 * 1024)
}

/// Run a program to its end within the limits: (stdout, stderr, success), or why it was stopped.
pub fn run_limited(cmd: Command, name: &str) -> Result<(Vec<u8>, Vec<u8>, bool), String> {
    let (limit, max_out) = run_limits();
    run_within(cmd, name, limit, max_out)
}

fn run_within(mut cmd: Command, name: &str, limit: std::time::Duration, max_out: u64) -> Result<(Vec<u8>, Vec<u8>, bool), String> {
    use std::io::Read;
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| crate::tf!("{name} non parte: {e}", "{name} does not start: {e}"))?;
    let (mut o, mut e) = (child.stdout.take(), child.stderr.take());
    let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let over2 = over.clone();
    let out = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(r) = o.as_mut() {
            let _ = r.take(max_out + 1).read_to_end(&mut buf);
        }
        let full = buf.len() as u64 > max_out;
        over2.store(full, std::sync::atomic::Ordering::SeqCst);
        (buf, full)
    });
    let err = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(r) = e.as_mut() {
            let _ = r.take(1024 * 1024).read_to_end(&mut buf);
        }
        buf
    });
    let started = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            // Too much output, or too long: stop it (nobody reads its pipe any more).
            Ok(None) if over.load(std::sync::atomic::Ordering::SeqCst) || started.elapsed() >= limit => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
            Err(e) => {
                let _ = child.kill();
                return Err(format!("{name}: {e}"));
            }
        }
    };
    let (stdout, full) = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    if full {
        return Err(crate::tf!("{name} ha prodotto più di {} MB: la cattura è troppo grande per questa operazione. Restringi con un filtro o un intervallo di pacchetti.", "{name} produced more than {} MB: the capture is too large for this operation. Narrow it with a filter or a range of packets.", max_out / (1024 * 1024)));
    }
    match status {
        Some(s) => Ok((stdout, stderr, s.success())),
        None => Err(crate::tf!("{name} non ha finito entro {} s ed è stato fermato: la cattura è troppo grande per questa operazione. Restringi con un filtro, o alza il limite con WIRE_TSHARK_TIMEOUT_S.", "{name} did not finish within {} s and was stopped: the capture is too large for this operation. Narrow it with a filter, or raise the limit with WIRE_TSHARK_TIMEOUT_S.", limit.as_secs())),
    }
}

/// The private copies of captures a confined tshark could not read where they are: the file,
/// its size and date when copied, and the copy.
type Copies = std::sync::Mutex<Vec<(PathBuf, u64, Option<std::time::SystemTime>, PathBuf)>>;
static COPIES: Copies = std::sync::Mutex::new(Vec::new());

fn stamp(file: &Path) -> Option<(u64, Option<std::time::SystemTime>)> {
    let m = std::fs::metadata(file).ok()?;
    Some((m.len(), m.modified().ok()))
}

/// The copy made earlier of this file, if the file has not changed since.
fn known_copy(file: &Path) -> Option<PathBuf> {
    let (len, date) = stamp(file)?;
    let list = COPIES.lock().unwrap_or_else(|e| e.into_inner());
    list.iter().find(|c| c.0 == file && c.1 == len && c.2 == date && c.3.is_file()).map(|c| c.3.clone())
}

/// Copy a capture into a folder of the temporary directory that only this user can enter,
/// replacing the copy of an older version of the same file.
fn private_copy(file: &Path) -> Result<PathBuf, String> {
    let (len, date) = stamp(file).ok_or(crate::t!("file illeggibile", "unreadable file"))?;
    let dir = std::env::temp_dir().join(format!("wire-orchestrator-agent-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    }
    let mut list = COPIES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = list.iter().position(|c| c.0 == file) {
        // Two readers of the same file at once: the second takes the copy the first one made,
        // and must not remove it under the first one's tshark.
        if list[i].1 == len && list[i].2 == date && list[i].3.is_file() {
            return Ok(list[i].3.clone());
        }
        let _ = std::fs::remove_file(&list[i].3);
        list.remove(i);
    }
    let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("pcapng");
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
    let copy = dir.join(format!("copia-{}.{ext}", NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    std::fs::copy(file, &copy).map_err(|e| e.to_string())?;
    list.push((file.to_owned(), len, date, copy.clone()));
    Ok(copy)
}

impl Tools {
    pub fn run(&self, args: &[std::ffi::OsString]) -> Result<Output, String> {
        // A capture this tshark was already refused: its private copy is read straight away.
        let mut args = args.to_vec();
        let asked = Self::file_arg(&args).map(|i| (i, PathBuf::from(&args[i])));
        if let Some((i, file)) = &asked {
            if let Some(copy) = known_copy(file) {
                args[*i] = copy.into();
            }
        }
        let out = self.run_once(&args)?;
        // Some systems confine tshark (Ubuntu's AppArmor profile lets it read only temporary
        // folders): a file this program can read and tshark cannot is read from a private copy.
        if let Some((i, file)) = asked {
            if !out.ok && out.stderr.contains("permission to read the file") && std::fs::File::open(&file).is_ok() && args[i] == file.as_os_str() {
                if let Ok(copy) = private_copy(&file) {
                    args[i] = copy.into();
                    return self.run_once(&args);
                }
            }
        }
        Ok(out)
    }

    fn run_once(&self, args: &[std::ffi::OsString]) -> Result<Output, String> {
        let mut cmd = Command::new(&self.tshark);
        cmd.args(args);
        let (stdout, stderr, ok) = run_limited(cmd, "tshark")?;
        Ok(Output { stdout: String::from_utf8_lossy(&stdout).into_owned(), stderr: clean_stderr(&String::from_utf8_lossy(&stderr)), ok })
    }

    /// Where the capture to read is among the arguments (`-r <file>`).
    fn file_arg(args: &[std::ffi::OsString]) -> Option<usize> {
        args.iter().position(|a| a == "-r").map(|i| i + 1).filter(|&i| i < args.len())
    }

    fn args<'a>(parts: impl IntoIterator<Item = &'a str>) -> Vec<std::ffi::OsString> {
        parts.into_iter().map(std::ffi::OsString::from).collect()
    }

    /// A tshark error as a sentence for the model.
    fn error(out: &Output, what: &str) -> String {
        let e = out.stderr.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| l.strip_prefix("tshark: ").unwrap_or(l)).collect::<Vec<_>>().join(" ");
        if e.is_empty() { crate::tf!("{what} non riuscito.", "{what} failed.") } else { format!("{what}: {e}") }
    }

    /// Every packet of a file as the list's rows.
    pub fn load_rows(&self, file: &Path) -> Result<Vec<Row>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        a.extend(Self::args(["-T", "fields", "-E", "occurrence=a", "-e", "frame.number", "-e", "frame.time_relative", "-e", "frame.time_epoch", "-e", "_ws.col.Source", "-e", "_ws.col.Destination", "-e", "_ws.col.Protocol", "-e", "frame.len", "-e", "_ws.col.Info", "-e", "tcp.stream", "-e", "udp.stream", "-e", "_ws.expert.severity", "-e", "frame.comment"]));
        a.push(format!("-Eseparator={SEP}").into());
        a.push(format!("-Eaggregator={AGG}").into());
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() {
            return Err(Self::error(&out, crate::t!("Lettura del file", "Reading the file")));
        }
        let mut rows = Vec::new();
        for line in out.stdout.lines() {
            let f: Vec<&str> = line.split(SEP).collect();
            if f.len() < 8 {
                continue;
            }
            let first = |s: &str| s.split(AGG).next().unwrap_or("").to_owned();
            let num = |s: &str| first(s).trim().parse::<u32>().ok();
            let Some(n) = num(f[0]) else { continue };
            let sev = f.get(10).and_then(|s| s.split(AGG).filter_map(|x| x.trim().parse::<u64>().ok()).filter_map(sev_level).max());
            rows.push(Row {
                n,
                t: first(f[1]).parse().unwrap_or(0.0),
                epoch: first(f[2]).parse().unwrap_or(0.0),
                src: first(f[3]),
                dst: first(f[4]),
                proto: first(f[5]),
                len: num(f[6]).unwrap_or(0),
                info: f[7].replace(AGG, ", "),
                tcp_stream: f.get(8).and_then(|s| num(s)),
                udp_stream: f.get(9).and_then(|s| num(s)),
                sev,
                comment: f.get(11).map(|s| s.replace(AGG, "\n")).filter(|s| !s.trim().is_empty()),
            });
        }
        Ok(rows)
    }

    /// The packets a display filter shows (frame numbers), or why the filter is wrong.
    pub fn filter_numbers(&self, file: &Path, filter: &str) -> Result<Vec<u32>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        // Two passes, like Wireshark's window: fields that point forward (dns.response_in,
        // http.response_in…) are known only after the whole file was read once.
        a.extend(Self::args(["-2", "-Y", filter, "-T", "fields", "-e", "frame.number"]));
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() && !out.stderr.is_empty() {
            return Err(filter_error(&out.stderr));
        }
        Ok(out.stdout.lines().filter_map(|l| l.trim().parse().ok()).collect())
    }

    /// Whether a display filter is well formed (with dftest when it's there).
    pub fn validate_filter(&self, filter: &str) -> Result<(), String> {
        let Some(dftest) = &self.dftest else { return Ok(()) };
        let mut cmd = Command::new(dftest);
        cmd.arg(filter);
        let (stdout, stderr, ok) = run_limited(cmd, "dftest")?;
        if ok {
            Ok(())
        } else {
            let e = clean_stderr(&String::from_utf8_lossy(&stderr));
            let o = String::from_utf8_lossy(&stdout);
            Err(filter_error(if e.is_empty() { &o } else { &e }))
        }
    }

    /// A packet's tree (every field with its name) and its expert items.
    pub fn packet_tree(&self, file: &Path, n: u32) -> Result<(Vec<TreeLine>, Vec<Expert>), String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        // Nothing after packet n changes how it reads: stop there.
        a.extend(Self::args(["-c", &n.to_string(), "-Y", &format!("frame.number == {n}"), "-T", "pdml"]));
        let out = self.run(&a)?;
        if out.stdout.trim().is_empty() {
            return Err(if out.stderr.is_empty() { crate::tf!("Non c'è un pacchetto {n}.", "There is no packet {n}.") } else { Self::error(&out, crate::t!("Lettura del pacchetto", "Reading the packet")) });
        }
        Ok(parse_pdml(&out.stdout))
    }

    /// A packet's bytes.
    pub fn packet_bytes(&self, file: &Path, n: u32) -> Result<Vec<u8>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        a.extend(Self::args(["-c", &n.to_string(), "-Y", &format!("frame.number == {n}"), "-T", "json", "-x"]));
        let out = self.run(&a)?;
        let v: serde_json::Value = serde_json::from_str(out.stdout.trim()).map_err(|_| crate::t!("byte non letti", "bytes not read").to_owned())?;
        let hex = v.pointer("/0/_source/layers/frame_raw/0").and_then(|x| x.as_str()).ok_or(crate::t!("byte non letti", "bytes not read"))?;
        Ok((0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()).collect())
    }

    /// A TCP or UDP stream's chunks: (from the client, bytes) in order.
    pub fn follow(&self, file: &Path, tcp: bool, stream: u32) -> Result<(String, String, Vec<(bool, Vec<u8>)>), String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        a.extend(Self::args(["-q", "-z", &format!("follow,{},raw,{stream}", if tcp { "tcp" } else { "udp" })]));
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() {
            return Err(Self::error(&out, crate::t!("Flusso", "Stream")));
        }
        let mut client = String::new();
        let mut server = String::new();
        let mut chunks = Vec::new();
        let mut inside = false;
        for line in out.stdout.lines() {
            if line.starts_with("Node 0:") {
                client = line[7..].trim().to_owned();
                inside = true;
                continue;
            }
            if line.starts_with("Node 1:") {
                server = line[7..].trim().to_owned();
                continue;
            }
            if !inside || line.starts_with("===") || line.starts_with("Follow:") || line.starts_with("Filter:") {
                continue;
            }
            let from_server = line.starts_with('\t');
            let hex = line.trim();
            if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                continue;
            }
            let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()).collect();
            chunks.push((!from_server, bytes));
        }
        if client.is_empty() && chunks.is_empty() {
            return Err(crate::tf!("Non c'è il flusso {} {stream}.", "There is no stream {} {stream}.", if tcp { "TCP" } else { "UDP" }));
        }
        Ok((client, server, chunks))
    }

    pub fn conversations(&self, file: &Path, layer: &str, filter: Option<&str>) -> Result<Vec<Conv>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        let z = match filter.filter(|f| !f.trim().is_empty()) {
            Some(f) => format!("conv,{layer},{f}"),
            None => format!("conv,{layer}"),
        };
        a.extend(Self::args(["-q", "-z", &z]));
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() {
            return Err(Self::error(&out, crate::t!("Conversazioni", "Conversations")));
        }
        let mut list = Vec::new();
        for line in out.stdout.lines() {
            let Some((a, rest)) = line.split_once("<->") else { continue };
            let toks: Vec<&str> = rest.split_whitespace().collect();
            if toks.len() < 7 {
                continue;
            }
            let b = toks[0].to_owned();
            let mut i = 1;
            let mut vals = [0u64; 6];
            let mut ok = true;
            for k in 0..3 {
                let Some((f, by, used)) = take_frames_bytes(&toks[i..]) else {
                    ok = false;
                    break;
                };
                vals[2 * k] = f;
                vals[2 * k + 1] = by;
                i += used;
            }
            if !ok {
                continue;
            }
            let start = toks.get(i).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let duration = toks.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            // The table's first pair is what B sent to A («<-»), the second what A sent to B.
            list.push(Conv { a: a.trim().to_owned(), b, ba_packets: vals[0], ba_bytes: vals[1], ab_packets: vals[2], ab_bytes: vals[3], packets: vals[4], bytes: vals[5], start, duration });
        }
        Ok(list)
    }

    pub fn endpoints(&self, file: &Path, layer: &str, filter: Option<&str>) -> Result<Vec<Endpoint>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        let z = match filter.filter(|f| !f.trim().is_empty()) {
            Some(f) => format!("endpoints,{layer},{f}"),
            None => format!("endpoints,{layer}"),
        };
        a.extend(Self::args(["-q", "-z", &z]));
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() {
            return Err(Self::error(&out, crate::t!("Endpoint", "Endpoints")));
        }
        let mut list = Vec::new();
        let mut in_table = false;
        for line in out.stdout.lines() {
            if line.contains("Packets") && line.contains("Bytes") {
                in_table = true;
                continue;
            }
            if !in_table || line.starts_with("===") || line.trim().is_empty() {
                continue;
            }
            let toks: Vec<&str> = line.split_whitespace().collect();
            if toks.len() < 7 {
                continue;
            }
            let addr = toks[0].to_owned();
            let mut i = 1;
            let mut vals = [0u64; 6];
            let mut ok = true;
            for k in 0..3 {
                let Some((f, by, used)) = take_frames_bytes(&toks[i..]) else {
                    ok = false;
                    break;
                };
                vals[2 * k] = f;
                vals[2 * k + 1] = by;
                i += used;
            }
            if !ok {
                continue;
            }
            list.push(Endpoint { addr, packets: vals[0], bytes: vals[1], tx_packets: vals[2], tx_bytes: vals[3], rx_packets: vals[4], rx_bytes: vals[5] });
        }
        Ok(list)
    }

    pub fn hierarchy(&self, file: &Path, filter: Option<&str>) -> Result<Vec<PhsRow>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        let z = match filter.filter(|f| !f.trim().is_empty()) {
            Some(f) => format!("io,phs,{f}"),
            None => "io,phs".to_owned(),
        };
        a.extend(Self::args(["-q", "-z", &z]));
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() {
            return Err(Self::error(&out, crate::t!("Gerarchia dei protocolli", "Protocol hierarchy")));
        }
        let mut rows = Vec::new();
        for line in out.stdout.lines() {
            let Some(fpos) = line.find("frames:") else { continue };
            let name_part = &line[..fpos];
            let name = name_part.trim();
            if name.is_empty() {
                continue;
            }
            let indent = name_part.len() - name_part.trim_start().len();
            let rest = &line[fpos..];
            let packets = rest.strip_prefix("frames:").and_then(|r| r.split_whitespace().next()).and_then(|s| s.parse().ok()).unwrap_or(0);
            let bytes = rest.find("bytes:").and_then(|p| rest[p + 6..].split_whitespace().next()).and_then(|s| s.parse().ok()).unwrap_or(0);
            rows.push(PhsRow { depth: indent / 2, name: name.to_owned(), packets, bytes });
        }
        Ok(rows)
    }

    /// Expert items grouped by message, with the packets they appear in.
    pub fn expert(&self, file: &Path, filter: Option<&str>) -> Result<Vec<ExpertRow>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        let y = match filter.filter(|f| !f.trim().is_empty()) {
            Some(f) => format!("_ws.expert && ({f})"),
            None => "_ws.expert".to_owned(),
        };
        a.extend(Self::args(["-Y", &y, "-T", "fields", "-E", "occurrence=a", "-e", "frame.number", "-e", "_ws.expert.severity", "-e", "_ws.expert.group", "-e", "_ws.expert.message"]));
        a.push(format!("-Eseparator={SEP}").into());
        a.push(format!("-Eaggregator={AGG}").into());
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() && !out.stderr.is_empty() {
            return Err(Self::error(&out, crate::t!("Avvisi esperti", "Expert notes")));
        }
        let mut groups: Vec<ExpertRow> = Vec::new();
        for line in out.stdout.lines() {
            let f: Vec<&str> = line.split(SEP).collect();
            if f.len() < 4 {
                continue;
            }
            let Ok(n) = f[0].trim().parse::<u32>() else { continue };
            let sevs: Vec<u8> = f[1].split(AGG).filter_map(|x| x.trim().parse::<u64>().ok()).filter_map(sev_level).collect();
            let grs: Vec<String> = f[2].split(AGG).filter_map(|x| x.trim().parse::<u64>().ok()).map(group_name).collect();
            let msgs: Vec<&str> = f[3].split(AGG).collect();
            for (i, m) in msgs.iter().enumerate() {
                if m.trim().is_empty() {
                    continue;
                }
                let sev = sevs.get(i).copied().or_else(|| sevs.first().copied()).unwrap_or(0);
                let group = grs.get(i).cloned().or_else(|| grs.first().cloned()).unwrap_or_default();
                match groups.iter_mut().find(|g| g.text == *m && g.sev == sev) {
                    Some(g) => {
                        if g.frames.last() != Some(&n) {
                            g.frames.push(n);
                        }
                    }
                    None => groups.push(ExpertRow { sev, group, text: m.to_string(), frames: vec![n] }),
                }
            }
        }
        groups.sort_by(|a, b| b.sev.cmp(&a.sev).then(b.frames.len().cmp(&a.frames.len())));
        Ok(groups)
    }

    /// The names the traffic reveals: DNS answers, TLS server names, HTTP hosts.
    pub fn names(&self, file: &Path) -> Result<Vec<NameRow>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        a.extend(Self::args(["-Y", "dns.flags.response == 1 || tls.handshake.extensions_server_name || http.host", "-T", "fields", "-E", "occurrence=a", "-e", "frame.number", "-e", "dns.qry.name", "-e", "dns.a", "-e", "dns.aaaa", "-e", "dns.cname", "-e", "tls.handshake.extensions_server_name", "-e", "http.host"]));
        a.push(format!("-Eseparator={SEP}").into());
        a.push(format!("-Eaggregator={AGG}").into());
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() && !out.stderr.is_empty() {
            return Err(Self::error(&out, crate::t!("Nomi", "Names")));
        }
        let mut rows: Vec<NameRow> = Vec::new();
        let mut add = |name: &str, source: &'static str, addrs: Vec<String>, n: u32| {
            let name = name.trim();
            if name.is_empty() {
                return;
            }
            match rows.iter_mut().find(|r| r.name == name && r.source == source) {
                Some(r) => {
                    r.count += 1;
                    for ad in addrs {
                        if !r.addrs.contains(&ad) {
                            r.addrs.push(ad);
                        }
                    }
                }
                None => rows.push(NameRow { name: name.to_owned(), source, addrs, first_frame: n, count: 1 }),
            }
        };
        for line in out.stdout.lines() {
            let f: Vec<&str> = line.split(SEP).collect();
            if f.len() < 7 {
                continue;
            }
            let Ok(n) = f[0].trim().parse::<u32>() else { continue };
            let split = |s: &str| s.split(AGG).map(str::trim).filter(|x| !x.is_empty()).map(str::to_owned).collect::<Vec<_>>();
            let qry = split(f[1]);
            if !qry.is_empty() {
                let mut addrs = split(f[2]);
                addrs.extend(split(f[3]));
                for c in split(f[4]) {
                    addrs.push(format!("→ {c}"));
                }
                add(&qry[0], "dns", addrs, n);
            }
            for s in split(f[5]) {
                add(&s, "sni", Vec::new(), n);
            }
            for h in split(f[6]) {
                add(&h, "http", Vec::new(), n);
            }
        }
        rows.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
        Ok(rows)
    }

    /// The values of `fields` in the packets that pass `filter`: one row per packet, with its
    /// number. Several values of one field in a packet are joined with ", ".
    pub fn fields(&self, file: &Path, fields: &[String], filter: Option<&str>) -> Result<Vec<(u32, Vec<String>)>, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        if let Some(f) = filter.map(str::trim).filter(|f| !f.is_empty()) {
            a.extend(Self::args(["-Y", f]));
        }
        a.extend(Self::args(["-2", "-T", "fields", "-E", "occurrence=a", "-e", "frame.number"]));
        for f in fields {
            a.extend(Self::args(["-e", f.as_str()]));
        }
        a.push(format!("-Eseparator={SEP}").into());
        a.push(format!("-Eaggregator={AGG}").into());
        let out = self.run(&a)?;
        if !out.ok && out.stdout.trim().is_empty() && !out.stderr.is_empty() {
            return Err(Self::error(&out, crate::t!("Campi", "Fields")));
        }
        let mut rows = Vec::new();
        for line in out.stdout.lines() {
            let mut f = line.split(SEP);
            let Some(Ok(n)) = f.next().map(|x| x.trim().parse::<u32>()) else { continue };
            let mut vals: Vec<String> = f.map(|v| v.split(AGG).map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ")).collect();
            vals.resize(fields.len(), String::new());
            rows.push((n, vals));
        }
        Ok(rows)
    }

    /// One of tshark's statistics (`-q -z <stat>`), as tshark prints it.
    pub fn stat(&self, file: &Path, stat: &str) -> Result<String, String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        a.extend(Self::args(["-q", "-z", stat]));
        let out = self.run(&a)?;
        if !out.ok || out.stdout.trim().is_empty() {
            return Err(Self::error(&out, crate::t!("Statistica", "Statistic")));
        }
        Ok(out.stdout)
    }

    /// The computer's capture interfaces (dumpcap -D, or tshark -D).
    pub fn interfaces(&self) -> Vec<Iface> {
        let prog = self.dumpcap.clone().unwrap_or_else(|| self.tshark.clone());
        let Ok(out) = Command::new(prog).arg("-D").stdin(Stdio::null()).output() else { return Vec::new() };
        let text = String::from_utf8_lossy(&out.stdout);
        text.lines()
            .filter_map(|l| {
                let (_, rest) = l.split_once(". ")?;
                let (name, friendly) = match rest.split_once(" (") {
                    Some((n, f)) => (n.trim(), f.trim_end_matches(')').trim()),
                    None => (rest.trim(), ""),
                };
                Some(Iface { name: name.to_owned(), friendly: friendly.to_owned() })
            })
            .collect()
    }

    /// Write the packets a filter shows to `out`.
    pub fn write_filtered(&self, file: &Path, filter: &str, out: &Path) -> Result<(), String> {
        let mut a = Self::args(["-r"]);
        a.push(file.as_os_str().to_owned());
        if !filter.trim().is_empty() {
            a.extend(Self::args(["-Y", filter]));
        }
        a.push("-w".into());
        a.push(out.as_os_str().to_owned());
        if out.extension().is_some_and(|e| e.eq_ignore_ascii_case("pcap") || e.eq_ignore_ascii_case("cap")) {
            a.extend(Self::args(["-F", "pcap"]));
        }
        let r = self.run(&a)?;
        if r.ok || out.is_file() { Ok(()) } else { Err(Self::error(&r, crate::t!("Salvataggio", "Saving"))) }
    }

    /// Copy a file with the agent's comments on the packets (editcap -a), or plainly.
    pub fn write_with_comments(&self, file: &Path, out: &Path, comments: &[(u32, String)]) -> Result<(), String> {
        let classic = out.extension().is_some_and(|e| e.eq_ignore_ascii_case("pcap") || e.eq_ignore_ascii_case("cap"));
        match (&self.editcap, comments.is_empty() || classic) {
            (Some(editcap), false) => {
                let mut c = Command::new(editcap);
                for (n, text) in comments {
                    c.arg("-a").arg(format!("{n}:{}", text.replace('\n', " ")));
                }
                c.arg(file).arg(out);
                let (_, stderr, ok) = run_limited(c, "editcap")?;
                if ok { Ok(()) } else { Err(format!("Salvataggio: {}", clean_stderr(&String::from_utf8_lossy(&stderr)))) }
            }
            _ => self.write_filtered(file, "", out),
        }
    }
}

/// «6291456» → warning level (0 chat, 1 note, 2 warning, 3 error).
fn sev_level(v: u64) -> Option<u8> {
    match v & 0x00e0_0000 {
        0x0020_0000 => Some(0),
        0x0040_0000 => Some(1),
        0x0060_0000 => Some(2),
        0x0080_0000 => Some(3),
        _ => None,
    }
}

pub fn sev_label(s: u8) -> &'static str {
    match s {
        3 => "error",
        2 => "warning",
        1 => "note",
        _ => "chat",
    }
}

fn group_name(v: u64) -> String {
    match v & 0xff00_0000 {
        0x0100_0000 => "Checksum",
        0x0200_0000 => "Sequence",
        0x0300_0000 => "Response",
        0x0400_0000 => "Request",
        0x0500_0000 => "Undecoded",
        0x0600_0000 => "Reassemble",
        0x0700_0000 => "Malformed",
        0x0800_0000 => "Debug",
        0x0900_0000 => "Protocol",
        0x0a00_0000 => "Security",
        0x0b00_0000 => "Comment",
        0x0c00_0000 => "Decryption",
        0x0d00_0000 => "Assumption",
        0x0e00_0000 => "Deprecated",
        0x0f00_0000 => "Receive",
        0x1000_0000 => "Interface",
        _ => "Other",
    }
    .to_owned()
}

/// «25 67 kB» → (25, 67000, tokens used).
fn take_frames_bytes(toks: &[&str]) -> Option<(u64, u64, usize)> {
    let frames: u64 = toks.first()?.parse().ok()?;
    let num: f64 = toks.get(1)?.replace(',', "").parse().ok()?;
    let (mult, used) = match toks.get(2).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("bytes") | Some("byte") => (1.0, 3),
        Some("kb") => (1000.0, 3),
        Some("mb") => (1_000_000.0, 3),
        Some("gb") => (1_000_000_000.0, 3),
        Some("tb") => (1_000_000_000_000.0, 3),
        _ => (1.0, 2),
    };
    Some((frames, (num * mult).round() as u64, used))
}

/// tshark's words about a wrong filter, in one sentence.
fn filter_error(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().map(|l| l.trim_end()).filter(|l| !l.trim().is_empty()).collect();
    let first = lines.first().map(|l| l.trim().strip_prefix("tshark: ").unwrap_or(l.trim()).strip_prefix("dftest: ").unwrap_or(l.trim())).unwrap_or(crate::t!("filtro non valido", "invalid filter"));
    crate::tf!("Filtro non valido: {first}", "Invalid filter: {first}")
}

fn xml_unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let ent = &rest[1..end];
        match ent {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            e if e.starts_with("#x") => out.push(u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32).unwrap_or('?')),
            e if e.starts_with('#') => out.push(e[1..].parse::<u32>().ok().and_then(char::from_u32).unwrap_or('?')),
            _ => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let j = tag[i..].find('"')? + i;
    Some(&tag[i..j])
}

/// The tree in tshark's PDML: protocols and fields with depth, showname and name.
fn parse_pdml(xml: &str) -> (Vec<TreeLine>, Vec<Expert>) {
    let mut lines = Vec::new();
    let mut expert = Vec::new();
    let mut depth = 0usize;
    let mut rest = xml;
    let mut pending: Option<Expert> = None;
    let mut expert_depth = 0usize;
    while let Some(i) = rest.find('<') {
        rest = &rest[i..];
        let Some(j) = rest.find('>') else { break };
        let tag = &rest[..=j];
        rest = &rest[j + 1..];
        if tag.starts_with("<?") || tag.starts_with("<!") {
            continue;
        }
        if tag.starts_with("</") {
            if (tag.starts_with("</proto") || tag.starts_with("</field")) && depth > 0 {
                depth -= 1;
                if pending.is_some() && depth < expert_depth {
                    if let Some(e) = pending.take() {
                        expert.push(e);
                    }
                }
            }
            continue;
        }
        let is_proto = tag.starts_with("<proto");
        let is_field = tag.starts_with("<field");
        if !is_proto && !is_field {
            continue;
        }
        let closing = tag.ends_with("/>");
        let name = attr(tag, "name").unwrap_or("");
        let showname = attr(tag, "showname").or_else(|| attr(tag, "show")).map(xml_unescape).unwrap_or_default();
        let hidden = attr(tag, "hide") == Some("yes");
        let pos = attr(tag, "pos").and_then(|p| p.parse().ok()).unwrap_or(0);
        let size = attr(tag, "size").and_then(|p| p.parse().ok()).unwrap_or(0);
        if name == "_ws.expert" {
            pending = Some(Expert { sev: 0, group: String::new(), text: showname.clone() });
            expert_depth = depth + 1;
        } else if let Some(e) = pending.as_mut() {
            match name {
                "_ws.expert.message" => e.text = attr(tag, "show").map(xml_unescape).unwrap_or(showname.clone()),
                "_ws.expert.severity" => e.sev = attr(tag, "show").and_then(|s| s.parse::<u64>().ok()).and_then(sev_level).unwrap_or(0),
                "_ws.expert.group" => e.group = attr(tag, "show").and_then(|s| s.parse::<u64>().ok()).map(group_name).unwrap_or_default(),
                _ => {}
            }
        }
        let abbr = if is_proto || name.starts_with("_ws.") || name.is_empty() { String::new() } else { name.to_owned() };
        if !name.starts_with("_ws.expert") && !(name.is_empty() && showname.is_empty()) && name != "geninfo" {
            lines.push(TreeLine { depth, text: showname, abbr, pos, size, hidden: hidden || name.starts_with("_ws.") });
        }
        if !closing {
            depth += 1;
        }
    }
    if let Some(e) = pending.take() {
        expert.push(e);
    }
    (lines, expert)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A capture a confined tshark cannot read where it is gets one private copy, used again
    /// until the file changes.
    #[test]
    fn a_capture_tshark_cannot_reach_is_read_from_a_private_copy() {
        let file = std::env::temp_dir().join(format!("woa-confined-{}.pcap", std::process::id()));
        std::fs::write(&file, b"first").unwrap();
        assert!(known_copy(&file).is_none());
        let copy = private_copy(&file).unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), b"first");
        assert_eq!(known_copy(&file), Some(copy.clone()));
        // A second reader of the unchanged file gets the same copy, not a new one.
        assert_eq!(private_copy(&file).unwrap(), copy);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(copy.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        }
        // The file changed: the old copy is no longer the file, and a new one replaces it.
        std::fs::write(&file, b"second, longer").unwrap();
        assert!(known_copy(&file).is_none());
        let again = private_copy(&file).unwrap();
        assert!(!copy.exists() && std::fs::read(&again).unwrap() == b"second, longer");
        let args = Tools::args(["-r", "x.pcap", "-T", "fields"]);
        assert_eq!(Tools::file_arg(&args), Some(1));
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(&again);
    }

    #[test]
    fn a_program_that_never_ends_is_stopped() {
        if cfg!(windows) {
            return;
        }
        let mut cmd = Command::new("sleep");
        cmd.arg("30");
        let started = std::time::Instant::now();
        let r = run_within(cmd, "sleep", std::time::Duration::from_secs(1), 1024);
        assert!(r.is_err_and(|e| e.contains("non ha finito entro 1 s")));
        assert!(started.elapsed().as_secs() < 10);
        // Too much output stops it too.
        let mut cmd = Command::new("yes");
        cmd.arg("pacchetto");
        assert!(run_within(cmd, "yes", std::time::Duration::from_secs(20), 4096).is_err_and(|e| e.contains("troppo grande")));
        let mut cmd = Command::new("echo");
        cmd.arg("ciao");
        assert_eq!(run_limited(cmd, "echo").map(|(o, _, ok)| (String::from_utf8_lossy(&o).trim().to_owned(), ok)), Ok(("ciao".to_owned(), true)));
    }

    #[test]
    fn tables_are_read() {
        assert_eq!(take_frames_bytes(&["25", "67", "kB", "x"]), Some((25, 67000, 3)));
        assert_eq!(take_frames_bytes(&["0", "0", "bytes"]), Some((0, 0, 3)));
        assert_eq!(sev_level(6291456), Some(2));
        assert_eq!(sev_level(8388608), Some(3));
        assert_eq!(group_name(150994944), "Protocol");
        assert_eq!(xml_unescape("a &lt; b &amp; &quot;c&quot; &#x41;"), "a < b & \"c\" A");
    }

    #[test]
    fn pdml_becomes_a_tree() {
        let xml = r#"<?xml version="1.0"?><pdml><packet><proto name="frame" showname="Frame 1: 60 bytes" size="60" pos="0"><field name="frame.len" showname="Frame Length: 60 bytes (480 bits)" size="0" pos="0" show="60"/></proto><proto name="ip" showname="Internet Protocol Version 4" size="20" pos="14"><field name="ip.src" showname="Source Address: 10.0.0.1" size="4" pos="26" show="10.0.0.1"/><field name="_ws.expert" showname="Expert Info (Warning/Malformed): bad" size="0" pos="0"><field name="_ws.expert.message" showname="Message: bad" show="bad"/><field name="_ws.expert.severity" show="6291456"/><field name="_ws.expert.group" show="117440512"/></field></proto></packet></pdml>"#;
        let (lines, expert) = parse_pdml(xml);
        assert_eq!(lines[0].text, "Frame 1: 60 bytes");
        assert_eq!(lines[1].depth, 1);
        assert_eq!(lines[1].abbr, "frame.len");
        assert_eq!(lines[3].abbr, "ip.src");
        assert_eq!(expert.len(), 1);
        assert_eq!((expert[0].sev, expert[0].group.as_str(), expert[0].text.as_str()), (2, "Malformed", "bad"));
    }

    /// With Wireshark installed, the sample capture is read end to end.
    #[test]
    fn the_sample_is_read_with_tshark() {
        let Ok(t) = locate(None) else { return };
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sample.pcapng");
        if !sample.exists() {
            return;
        }
        let rows = t.load_rows(&sample).unwrap();
        assert!(rows.len() > 50);
        assert_eq!(rows[0].n, 1);
        let dns = t.filter_numbers(&sample, "dns").unwrap();
        assert!(!dns.is_empty());
        assert!(t.filter_numbers(&sample, "dnz").is_err());
        let (tree, _) = t.packet_tree(&sample, 1).unwrap();
        assert!(tree.iter().any(|l| l.abbr == "frame.len"));
        assert!(!t.packet_bytes(&sample, 1).unwrap().is_empty());
        assert!(!t.hierarchy(&sample, None).unwrap().is_empty());
        assert!(!t.conversations(&sample, "udp", None).unwrap().is_empty());
        assert!(!t.endpoints(&sample, "ip", None).unwrap().is_empty());
        assert!(!t.expert(&sample, None).unwrap().is_empty());
    }
}
