use std::{
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

const HAND: &str = "PF_DRAFT";
const EACH: usize = 1200 << 20;
const CORES: usize = 3;

pub fn asked() -> Option<PathBuf> {
    std::env::var_os(HAND).filter(|p| !p.is_empty()).map(PathBuf::from)
}

pub fn lanes(jobs: usize, cores: usize, room: Option<usize>) -> usize {
    jobs.min(cores / CORES).min(room.map_or(1, |r| r / EACH)).max(1)
}

pub fn drafts(jobs: &[(usize, String)], lanes: usize, cores: usize) -> Vec<Result<String, String>> {
    let next = AtomicUsize::new(0);
    let made: Vec<Mutex<Option<Result<String, String>>>> = jobs.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..lanes {
            s.spawn(|| {
                while let Some((n, out)) = jobs.get(next.fetch_add(1, Ordering::SeqCst)).map(|j| (j.0, &j.1)) {
                    let done = one(n, out, (cores.div_ceil(lanes) + 1).min(cores));
                    crate::beat::more(1);
                    let k = jobs.iter().position(|j| j.0 == n).unwrap_or(0);
                    if let Ok(mut m) = made[k].lock() {
                        *m = Some(done);
                    }
                }
            });
        }
    });
    made.into_iter().map(|m| m.into_inner().ok().flatten().unwrap_or_else(|| Err("a draft broke off".into()))).collect()
}

fn one(n: usize, out: &str, cores: usize) -> Result<String, String> {
    let note = std::env::temp_dir().join(format!("postyframes-draft-{}-{n}.txt", std::process::id()));
    let _ = std::fs::remove_file(&note);
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let done = Command::new(me)
        .args(std::env::args_os().skip(1))
        .args(["--film", &n.to_string(), "-o", out])
        .env(HAND, &note)
        .env("PF_CORES", cores.to_string())
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("the draft of film {n} did not start: {e}"));
    let said = std::fs::read_to_string(&note);
    let _ = std::fs::remove_file(&note);
    let done = done?;
    said.map_err(|_| {
        let text = String::from_utf8_lossy(&done.stderr);
        let why = text.lines().filter(|l| !l.starts_with(crate::beat::MARK)).collect::<Vec<_>>().join("\n");
        if why.trim().is_empty() { format!("the draft of film {n} broke off ({})", done.status) } else { why }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_share_the_machine_only_as_far_as_cores_and_memory_go() {
        let gb = |n: usize| Some(n << 30);
        assert_eq!(lanes(6, 10, gb(32)), 3);
        assert_eq!(lanes(2, 10, gb(32)), 2);
        assert_eq!(lanes(6, 24, gb(3)), 2);
        assert_eq!(lanes(6, 2, gb(32)), 1);
        assert_eq!(lanes(6, 10, None), 1);
        assert_eq!(lanes(6, 10, gb(1)), 1);
    }
}
