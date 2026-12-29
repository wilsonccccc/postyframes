use crate::{net, net::Host, pack, spread};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::{Child, Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant},
};

static OPEN: Mutex<Vec<Child>> = Mutex::new(vec![]);

const FIND: &str = "PATH=\"$HOME/.postyframes/bin:$PATH\"; export PATH; command -v postyframes >/dev/null || { echo PF_NONE; exit 0; }; command -v ffmpeg >/dev/null || { echo PF_NOFFMPEG; exit 0; }; ";

const SERVE: &str = "IFS= read -r PF_TOKEN; export PF_TOKEN; d=$(mktemp -d) || exit 1; postyframes serve --listen 127.0.0.1:PORT --folder \"$d/films\" --max-mb 20000 --max-disk 40000 --max-length 100000 --max-minutes 600 </dev/null & p=$!; trap 'kill $p 2>/dev/null; rm -rf \"$d\"' EXIT HUP INT TERM; (while kill -0 $p 2>/dev/null; do sleep 1; done; echo PF_ENDED) & cat >/dev/null";

const SETUP: &str = "set -e; if ! command -v ffmpeg >/dev/null || ! command -v curl >/dev/null; then if command -v apt-get >/dev/null; then s=; [ \"$(id -u)\" = 0 ] || s='sudo -n'; $s apt-get update -q && $s env DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends curl ca-certificates ffmpeg libfontconfig1; else echo 'this machine has no apt-get: install ffmpeg and curl on it yourself' >&2; exit 1; fi; fi; curl -fsSL https://raw.githubusercontent.com/xhusnain/postyframes/main/install.sh | sh";

pub fn is(name: &str) -> bool {
    name.starts_with("ssh:")
}

fn place(name: &str) -> Result<(String, Option<u16>), String> {
    let bad = || format!("\"{name}\" is not a machine to reach by SSH. Write it like ssh:user@host or ssh:user@host:2222");
    let rest = name.trim_start_matches("ssh:").trim_start_matches("//").trim_end_matches('/');
    let (to, port) = match rest.rsplit_once(':') {
        Some((h, p)) => (h, Some(p.parse::<u16>().map_err(|_| bad())?)),
        None => (rest, None),
    };
    let fine = |s: &str| !s.is_empty() && !s.starts_with(['-', '.']) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if to.split('@').count() > 2 || !to.split('@').all(fine) {
        return Err(bad());
    }
    Ok((to.to_string(), port))
}

fn ssh(to: &str, port: Option<u16>, extra: &[String]) -> Command {
    let mut c = Command::new("ssh");
    c.args(["-T", "-o", "BatchMode=yes", "-o", "ConnectTimeout=15", "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=4"]).args(extra);
    if let Some(p) = port {
        c.args(["-p", &p.to_string()]);
    }
    c.args(["--", to]);
    c
}

fn why(to: &str, said: &str) -> String {
    let last = said.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("ssh gave no reason").to_string();
    let help = if said.contains("Host key verification") || said.contains("Permission denied") { format!(". Connect once by hand, so that this computer knows it and gets in with a key: ssh {to}") } else { String::new() };
    format!("{to} can't be reached by SSH: {last}{help}")
}

fn free() -> Result<u16, String> {
    TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).map_err(|e| format!("no free port here: {e}"))
}

pub fn open(name: &str) -> Result<Host, String> {
    let (to, port) = place(name)?;
    let token = net::secret();
    let (here, there) = (free()?, 20_000 + (u16::from_str_radix(&net::secret()[..4], 16).unwrap_or(7) % 40_000));
    let extra = ["-o".to_string(), "ExitOnForwardFailure=yes".into(), "-L".into(), format!("127.0.0.1:{here}:127.0.0.1:{there}")];
    let mut child = ssh(&to, port, &extra).arg(format!("{FIND}{}", SERVE.replace("PORT", &there.to_string()))).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ssh can't be started here: {e}"))?;
    let sent = child.stdin.as_mut().ok_or("ssh takes no input")?.write_all(format!("{token}\n").as_bytes());
    if let Some(e) = sent.err().filter(|e| e.kind() != std::io::ErrorKind::BrokenPipe) {
        return Err(format!("{to}: {e}"));
    }
    let (tell, told) = std::sync::mpsc::channel();
    let out = child.stdout.take().ok_or("ssh gives no output")?;
    std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(|l| drop(tell.send(l))));
    let mut err = child.stderr.take().ok_or("ssh gives no output")?;
    let said = std::thread::spawn(move || {
        let mut t = String::new();
        let _ = err.read_to_string(&mut t);
        t
    });
    let mut host = Host::new(&format!("127.0.0.1:{here}"), Some(token))?;
    host.name = to.clone();
    let setup = format!("Set it up with: postyframes machines {name} --setup");
    let begun = Instant::now();
    let fail = |mut child: Child, m: String| {
        let _ = child.kill();
        let _ = child.wait();
        Err(m)
    };
    loop {
        match told.recv_timeout(Duration::from_millis(100)) {
            Ok(l) if l.trim() == "PF_NONE" => return fail(child, format!("{to} has no postyframes yet. {setup}")),
            Ok(l) if l.trim() == "PF_NOFFMPEG" => return fail(child, format!("{to} has no ffmpeg yet. {setup}")),
            Ok(l) if l.trim() == "PF_ENDED" => return fail(child, format!("the postyframes on {to} did not start. {setup}")),
            Ok(l) if l.contains(" draws films for other machines on ") => break,
            Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => {
                let _ = child.wait();
                return Err(why(&to, &said.join().unwrap_or_default()));
            }
        }
        if begun.elapsed().as_secs() > 40 {
            return fail(child, format!("{to} did not answer in 40 s"));
        }
    }
    let mut last = String::new();
    while begun.elapsed().as_secs() < 60 {
        match spread::ask(&host) {
            Ok(_) => {
                OPEN.lock().map_err(|_| "machines")?.push(child);
                return Ok(host);
            }
            Err((_, e)) => last = e,
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    fail(child, format!("{to}: {last}"))
}

pub fn close() {
    if let Ok(mut all) = OPEN.lock() {
        for mut c in all.drain(..) {
            drop(c.stdin.take());
            let begun = Instant::now();
            while begun.elapsed().as_secs() < 3 && c.try_wait().is_ok_and(|s| s.is_none()) {
                std::thread::sleep(Duration::from_millis(30));
            }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

pub fn setup(name: &str) -> Result<String, String> {
    let (to, port) = place(name)?;
    let done = ssh(&to, port, &[]).arg(SETUP).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).output().map_err(|e| format!("ssh can't be started here: {e}"))?;
    if !done.status.success() {
        return Err(why(&to, &String::from_utf8_lossy(&done.stderr)));
    }
    Ok(format!("{to}  has postyframes and ffmpeg now. It needs the same release as this computer, {}", pack::VERSION))
}
