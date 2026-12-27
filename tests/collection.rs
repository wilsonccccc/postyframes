use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LICENCES: [&str; 4] = ["Apache-2.0", "MIT", "CC0-1.0", "CC-BY-4.0"];
const TEXT: [&str; 3] = ["html", "json", "txt"];

fn faults(dir: &Path, table: &str) -> Vec<String> {
    let folder = dir.file_name().unwrap().to_string_lossy().to_string();
    let mut out = vec![];
    let Some(e) = fs::read_to_string(dir.join("entry.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
        return vec![format!("{folder}: entry.json is missing or can't be read")];
    };
    let said = |k: &str| e[k].as_str().unwrap_or("").trim().to_string();
    for k in ["name", "kind", "for", "by", "source", "licence", "engine"] {
        if said(k).is_empty() {
            out.push(format!("{folder}: entry.json has no \"{k}\""));
        }
    }
    if !e["change"].as_object().is_some_and(|c| !c.is_empty()) {
        out.push(format!("{folder}: entry.json has no \"change\""));
    }
    if !LICENCES.contains(&said("licence").as_str()) {
        out.push(format!("{folder}: licence \"{}\" is not one of {}", said("licence"), LICENCES.join(", ")));
    }
    if !said("source").starts_with("https://") && said("source") != "made for this collection" {
        out.push(format!("{folder}: source is an address, or \"made for this collection\""));
    }
    if !said("by").contains("](https://") {
        out.push(format!("{folder}: by needs a link"));
    }
    let film = fs::read_to_string(dir.join("film.html")).unwrap_or_default();
    let fits = match said("kind").as_str() {
        "scene" => dir.join("scene.html").exists() && film.contains("src=\"scene.html\""),
        "movement" => film.matches("<style id=\"take\">").count() == 1,
        _ => false,
    };
    if !fits {
        out.push(format!("{folder}: a scene has scene.html and a film.html that loads it, a movement has one <style id=\"take\"> in film.html"));
    }
    let mut size = 0;
    for f in fs::read_dir(dir).unwrap().flatten().filter(|f| !f.file_name().to_string_lossy().starts_with('.')) {
        let p = f.path();
        size += f.metadata().unwrap().len();
        let text = p.extension().is_some_and(|x| TEXT.contains(&x.to_string_lossy().as_ref()));
        if p.is_dir() || !text && !p.with_extension("licence.txt").exists() {
            out.push(format!("{folder}: {} has no licence beside it", f.file_name().to_string_lossy()));
        }
    }
    if size > 3_000_000 {
        out.push(format!("{folder}: larger than 3 MB"));
    }
    let row = format!("| [{}]({folder}) | {} | {} | {} | {} |", said("name"), said("kind"), said("for"), said("by"), said("licence"));
    if !table.contains(&row) {
        out.push(format!("{folder}: README.md needs this row:\n{row}"));
    }
    out
}

fn entries() -> (PathBuf, Vec<PathBuf>, String) {
    let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("collection");
    let mut all: Vec<PathBuf> = fs::read_dir(&home).unwrap().flatten().map(|f| f.path()).filter(|p| p.is_dir() && !p.file_name().unwrap().to_string_lossy().starts_with('.')).collect();
    all.sort();
    let table = fs::read_to_string(home.join("README.md")).unwrap().replace("\r\n", "\n");
    (home, all, table)
}

#[test]
fn every_entry_of_the_collection_has_a_source_and_a_licence() {
    let (_, all, table) = entries();
    let wrong: Vec<String> = all.iter().flat_map(|d| faults(d, &table)).collect();
    assert!(all.len() >= 3 && wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(table.lines().filter(|l| l.starts_with("| [")).count(), all.len());
}

#[test]
fn every_film_of_the_collection_passes_the_check() {
    for d in entries().1 {
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("check").arg(d.join("film.html")).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success() && text.contains(" 0 errors"), "{}: {text}", d.display());
    }
}

#[test]
fn an_entry_of_the_collection_without_a_licence_is_refused() {
    let (home, _, table) = entries();
    let d = std::env::temp_dir().join(format!("postyframes-collection-{}", std::process::id())).join("postcard");
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    for f in ["entry.json", "film.html", "scene.html"] {
        fs::copy(home.join("postcard").join(f), d.join(f)).unwrap();
    }
    assert!(faults(&d, &table).is_empty(), "{:?}", faults(&d, &table));
    fs::write(d.join("song.mp3"), "x").unwrap();
    assert!(faults(&d, &table).iter().any(|f| f.contains("song.mp3 has no licence")));
    fs::write(d.join("song.licence.txt"), "CC0").unwrap();
    assert!(faults(&d, &table).is_empty());
    let good = fs::read_to_string(d.join("entry.json")).unwrap();
    for (from, to, said) in [("Apache-2.0", "", "has no \"licence\""), ("Apache-2.0", "CC-BY-NC-4.0", "is not one of"), ("made for this collection", "", "has no \"source\""), ("made for this collection", "found online", "source is an address")] {
        fs::write(d.join("entry.json"), good.replace(from, to)).unwrap();
        assert!(faults(&d, &table).iter().any(|f| f.contains(said)), "{to}: {:?}", faults(&d, &table));
    }
    let _ = fs::remove_dir_all(d.parent().unwrap());
}
