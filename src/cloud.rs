use crate::{Args, farm, pack};
use serde_json::Value;
use std::{
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

const RECIPE: &str = include_str!("../.github/workflows/postyframes.yml");
const FILE: &str = "postyframes.yml";
const MOST: usize = 20;

fn gh(args: &[&str]) -> Result<String, String> {
    let out = Command::new(std::env::var_os("PF_GH").unwrap_or("gh".into())).args(args).output().map_err(|_| "cloud works through the GitHub command line, `gh`, which was not found. Install it from https://cli.github.com and sign in with: gh auth login")?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(format!("gh {}: {}", args.iter().take(2).copied().collect::<Vec<_>>().join(" "), if said.is_empty() { "it gave no reason".into() } else { said }))
}

fn setup() -> Result<bool, String> {
    let root = Command::new("git").args(["rev-parse", "--show-toplevel"]).output().ok().filter(|o| o.status.success()).map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).ok_or("cloud --setup writes a workflow into a GitHub repository of yours. Run it inside one")?;
    let at = root.join(".github/workflows").join(FILE);
    if std::fs::read_to_string(&at).is_ok_and(|t| t == RECIPE) {
        println!("{}  is there already and up to date", at.display());
        return Ok(true);
    }
    if at.exists() && !std::fs::read_to_string(&at).is_ok_and(|t| t.starts_with("name: postyframes\n")) {
        return Err(format!("{} is another file, so it was left as it is", at.display()));
    }
    std::fs::create_dir_all(at.parent().unwrap_or(&root)).and_then(|()| std::fs::write(&at, RECIPE)).map_err(|e| format!("can't write {}: {e}", at.display()))?;
    println!("{}  the workflow that draws films. Commit it and push it to the main branch of your repository. Then: postyframes cloud film.html -o film.mp4", at.display());
    Ok(true)
}

struct Job<'a> {
    repo: &'a str,
    tag: String,
    dir: PathBuf,
    sent: bool,
}

impl Drop for Job<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        if self.sent && let Err(e) = gh(&["release", "delete", &self.tag, "-R", self.repo, "--yes"]) {
            eprintln!("warning: the packs are still in {} as the draft release {}. Remove them with: gh release delete {} -R {} ({e})", self.repo, self.tag, self.tag, self.repo);
        }
    }
}

fn read(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|_| format!("gh answered something unexpected: {}", text.chars().take(200).collect::<String>()))
}

pub fn command(a: &Args) -> Result<bool, String> {
    if a.setup {
        return setup();
    }
    if a.files.is_empty() {
        return Err("which film? postyframes cloud film.html -o film.mp4 draws it on GitHub machines, in a repository of yours. First, once: postyframes cloud --setup".into());
    }
    let begun = Instant::now();
    let mut ask = vec!["repo", "view"];
    ask.extend(a.repo.as_deref());
    ask.extend(["--json", "nameWithOwner,visibility"]);
    let about = read(&gh(&ask)?)?;
    let repo = about["nameWithOwner"].as_str().ok_or("gh names no repository")?.to_string();
    let open = about["visibility"].as_str() != Some("PRIVATE");
    if open && !a.public {
        return Err(format!("{repo} is not private: while the film is drawn, others can download its parts. Say --public if that is fine (public repositories pay nothing for the machines), or take a private one with --repo owner/name (it uses your free minutes, then costs money)"));
    }
    gh(&["workflow", "view", FILE, "-R", &repo]).map_err(|_| format!("{repo} has no {FILE} on its main branch yet, or it is switched off. In that repository run: postyframes cloud --setup, then commit and push the file"))?;
    let tag = format!("postyframes-{}", &crate::net::secret()[..12]);
    let mut job = Job { repo: &repo, dir: std::env::temp_dir().join(&tag), tag, sent: false };
    std::fs::create_dir_all(&job.dir).map_err(|e| format!("can't make {}: {e}", job.dir.display()))?;
    let tasks = crate::tasks(a, &a.format)?;
    let (packs, work) = farm::packs(a, &tasks, &job.dir)?;
    if packs.len() < tasks.len() {
        return Ok(false);
    }
    let parts = a.parts.unwrap_or(((work / 60.0).ceil() as usize).clamp(2, 12)).clamp(1, MOST).to_string();
    println!("{} film{} packed, about {:.0} s of work for one processor core. {repo} draws {} in {parts} part{}", packs.len(), if packs.len() == 1 { "" } else { "s" }, work, if packs.len() == 1 { "it" } else { "them" }, if parts == "1" { "" } else { "s" });
    let mut send = vec!["release", "create", &job.tag, "-R", &repo, "--draft", "--title", &job.tag, "--notes", "Films on their way through postyframes cloud. Removed when they are done."];
    send.extend(packs.iter().map(String::as_str));
    job.sent = true;
    gh(&send)?;
    let version = format!("v{}", pack::VERSION);
    gh(&["workflow", "run", FILE, "-R", &repo, "-f", &format!("job={}", job.tag), "-f", &format!("parts={parts}"), "-f", &format!("version={version}")])?;
    let wait = Duration::from_millis(std::env::var("PF_CLOUD_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(6000));
    let (id, page) = (0..20).find_map(|_| {
        std::thread::sleep(wait);
        let all = read(&gh(&["run", "list", "-R", &repo, "--workflow", FILE, "--limit", "30", "--json", "databaseId,displayTitle,url"]).ok()?).ok()?;
        all.as_array()?.iter().find(|r| r["displayTitle"] == job.tag.as_str()).map(|r| (r["databaseId"].to_string(), r["url"].as_str().unwrap_or("").to_string()))
    }).ok_or("GitHub did not start the work within two minutes. Is Actions switched on in this repository?")?;
    println!("Drawing: {page}");
    let (mut last, mut misses) = (String::new(), 0);
    loop {
        std::thread::sleep(wait);
        let v = match gh(&["run", "view", &id, "-R", &repo, "--json", "status,conclusion,jobs"]).and_then(|t| read(&t)) {
            Ok(v) => v,
            Err(e) if misses >= 10 => return Err(e),
            Err(_) => {
                misses += 1;
                continue;
            }
        };
        misses = 0;
        let jobs: Vec<&Value> = v["jobs"].as_array().into_iter().flatten().filter(|j| j["name"].as_str().is_some_and(|n| n.starts_with("part"))).collect();
        let done = jobs.iter().filter(|j| j["status"] == "completed").count();
        let now = format!("{done} of {parts} parts drawn");
        crate::beat::now(now.clone());
        if now != last {
            println!("{:.0} s  {now}", begun.elapsed().as_secs_f64());
            last = now;
        }
        if v["status"] == "completed" {
            if v["conclusion"] != "success" {
                println!("warning: not every part was drawn there ({}). This computer draws what is missing. Why: {page}", v["conclusion"].as_str().unwrap_or("no reason given"));
            }
            break;
        }
        if begun.elapsed().as_secs() > 4 * 3600 {
            return Err(format!("it takes longer than 4 hours. Look at {page}"));
        }
    }
    let home = job.dir.join("parts");
    let got = gh(&["run", "download", &id, "-R", &repo, "-p", "part-*", "-D", &home.to_string_lossy()]);
    let mut files = packs.clone();
    files.extend(std::fs::read_dir(&home).into_iter().flatten().flatten().flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten()).map(|f| f.path().to_string_lossy().to_string()).filter(|f| f.ends_with(".part")));
    if files.len() == packs.len() {
        return Err(format!("no part came back{}. Look at {page}", got.err().map_or(String::new(), |e| format!(": {e}"))));
    }
    let made = job.dir.join("made");
    farm::bring(&files, &tasks, &made)?;
    let _ = gh(&["run", "delete", &id, "-R", &repo]);
    println!("All done in {:.0} s. The packs and the parts were removed from {repo}", begun.elapsed().as_secs_f64());
    Ok(true)
}
