use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LICENCES: [&str; 4] = ["Apache-2.0", "MIT", "CC0-1.0", "CC-BY-4.0"];
const TEXT: [&str; 3] = ["html", "json", "txt"];
const MEDIA: [&str; 14] = ["png", "jpg", "jpeg", "webp", "gif", "svg", "mp3", "wav", "ogg", "m4a", "ttf", "otf", "woff2", "mp4"];
const UNSEEN: [&str; 2] = [".DS_Store", ".postyframes"];

fn named(text: &str) -> Vec<&'static str> {
    let t = text.to_lowercase().replace("http://www.w3.org/", "");
    let tries = [
        ("a script", &["<script", " js="][..]),
        ("an address on the network", &["://", "=\"//", "url(//", "url('//", "url(\"//", "@import"][..]),
        ("a path that leaves the folder", &["../", "..\\", "=\"/", "='/", "url(/", "url('/", "url(\"/", "~/"][..]),
        ("a file written into the text (data:)", &["data:"][..]),
        ("a character code (&#) or a hidden folder", &["&#", ".postyframes"][..]),
    ];
    tries.iter().filter(|(_, signs)| signs.iter().any(|s| t.contains(s))).map(|t| t.0).collect()
}

fn free(licence: &str) -> bool {
    let said: Vec<&str> = licence.lines().filter_map(|l| l.strip_prefix("Licence:")).map(str::trim).collect();
    !said.is_empty() && said.iter().all(|l| LICENCES.contains(l))
}

fn link(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn loose(home: &Path) -> Vec<String> {
    let mut out = vec![];
    for f in fs::read_dir(home).unwrap().flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        let folder = f.path().is_dir() && !link(&f.path()) && !name.starts_with('.');
        if !folder && name != "README.md" && name != ".DS_Store" {
            out.push(format!("collection/{name} is not an entry: only folders and README.md stand here"));
        }
    }
    out
}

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
    let source = said("source");
    if source != "made for this collection" && !source.strip_prefix("https://").is_some_and(|a| a.contains('.') && !a.contains(' ')) {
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
    for f in fs::read_dir(dir).unwrap().flatten() {
        let name = f.file_name().to_string_lossy().to_string();
        let p = f.path();
        if UNSEEN.contains(&name.as_str()) {
            continue;
        }
        if link(&p) || p.is_dir() || name.starts_with('.') {
            out.push(format!("{folder}: {name} is a link, a folder or a hidden file: put the files themselves here"));
            continue;
        }
        size += f.metadata().unwrap().len();
        let kind = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        let text = TEXT.contains(&kind.as_str());
        if !text && !MEDIA.contains(&kind.as_str()) {
            out.push(format!("{folder}: {name} is not a kind of file the collection takes"));
            continue;
        }
        let own = name == "entry.json" || kind == "html" || kind == "txt";
        if !own && !fs::read_to_string(p.with_extension("licence.txt")).is_ok_and(|l| free(&l)) {
            out.push(format!("{folder}: {name} has no licence beside it: a .licence.txt with a line \"Licence: \" and one of {}", LICENCES.join(", ")));
        }
        if name != "entry.json" && !name.ends_with(".licence.txt") && (text || kind == "svg") {
            match fs::read_to_string(&p) {
                Ok(t) => out.extend(named(&t).iter().map(|what| format!("{folder}: {name} holds {what}"))),
                Err(_) => out.push(format!("{folder}: {name} is not text")),
            }
        }
    }
    if size > 3_000_000 {
        out.push(format!("{folder}: larger than 3 MB"));
    }
    let row = format!("| [{}]({folder}) | {} | {} | {} | {} |", said("name"), said("kind"), said("for"), said("by"), said("licence"));
    if !table.contains(&row) {
        out.push(format!("{folder}: README.md needs this row:\n{row}"));
    }
    if link(dir) {
        out.push(format!("{folder}: the folder is a link"));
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
    let (home, all, table) = entries();
    let wrong: Vec<String> = loose(&home).into_iter().chain(all.iter().flat_map(|d| faults(d, &table))).collect();
    assert!(all.len() >= 3 && wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(table.lines().filter(|l| l.starts_with("| [")).count(), all.len());
}

#[test]
fn every_film_of_the_collection_passes_the_check() {
    for d in entries().1 {
        let o = Command::new(env!("CARGO_BIN_EXE_postyframes")).arg("check").arg(d.join("film.html")).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success() && text.contains(" 0 errors"), "{}: {text}", d.display());
        let length = text.split("film length ").nth(1).and_then(|t| t.split(' ').next()).and_then(|n| n.parse::<f64>().ok());
        assert!(length.is_some_and(|s| (3.0..=8.0).contains(&s)), "{}: a film of the collection is 3 to 8 seconds: {text}", d.display());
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
    for words in ["", "CC0", "Licence: CC-BY-NC-4.0", "Licence: CC0-1.0\nLicence: all rights reserved"] {
        fs::write(d.join("song.licence.txt"), words).unwrap();
        assert!(faults(&d, &table).iter().any(|f| f.contains("song.mp3 has no licence")), "{words}");
    }
    fs::write(d.join("song.licence.txt"), "Song by somebody\nLicence: CC0-1.0\nhttps://example.org/song\n").unwrap();
    assert!(faults(&d, &table).is_empty(), "{:?}", faults(&d, &table));
    for (name, said) in [(".song.mp3", "hidden file"), ("run.js", "not a kind"), ("moves.json", "has no licence")] {
        fs::write(d.join(name), "{}").unwrap();
        assert!(faults(&d, &table).iter().any(|f| f.contains(name) && f.contains(said)), "{name}: {:?}", faults(&d, &table));
        fs::remove_file(d.join(name)).unwrap();
    }
    let scene = fs::read_to_string(d.join("scene.html")).unwrap();
    for (put, said) in [
        ("<SCRIPT>emit('x')</SCRIPT>", "a script"),
        ("<draw js=\"f\"/>", "a script"),
        ("<img src=\"https://example.org/a.png\"/>", "an address"),
        ("<img src=\"//example.org/a.png\"/>", "an address"),
        ("<img src=\"../../secret.png\"/>", "leaves the folder"),
        ("<img src=\"/etc/a.png\"/>", "leaves the folder"),
        ("<img src=\"data:image/png;base64,AAAA\"/>", "data:"),
        ("<img src=\"&#46;&#46;/a.png\"/>", "character code"),
    ] {
        fs::write(d.join("scene.html"), format!("{scene}{put}")).unwrap();
        assert!(faults(&d, &table).iter().any(|f| f.contains(said)), "{put}: {:?}", faults(&d, &table));
    }
    fs::write(d.join("scene.html"), &scene).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(home.join("postcard").join("scene.html"), d.join("other.html")).unwrap();
        assert!(faults(&d, &table).iter().any(|f| f.contains("other.html is a link")));
        fs::remove_file(d.join("other.html")).unwrap();
    }
    assert!(loose(d.parent().unwrap()).is_empty());
    fs::write(d.parent().unwrap().join("song.mp3"), "x").unwrap();
    assert!(loose(d.parent().unwrap()).iter().any(|f| f.contains("song.mp3")));
    let good = fs::read_to_string(d.join("entry.json")).unwrap();
    for (from, to, said) in [("Apache-2.0", "", "has no \"licence\""), ("Apache-2.0", "CC-BY-NC-4.0", "is not one of"), ("made for this collection", "", "has no \"source\""), ("made for this collection", "found online", "source is an address")] {
        fs::write(d.join("entry.json"), good.replace(from, to)).unwrap();
        assert!(faults(&d, &table).iter().any(|f| f.contains(said)), "{to}: {:?}", faults(&d, &table));
    }
    let _ = fs::remove_dir_all(d.parent().unwrap());
}
