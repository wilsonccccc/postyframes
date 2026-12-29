const TEXT: &str = include_str!("../assets/shelf.txt");

pub struct Piece {
    pub name: &'static str,
    pub kind: &'static str,
    pub when: &'static str,
    pub code: &'static str,
}

pub const KINDS: [(&str, &str); 7] = [
    ("title", "openings and headlines"),
    ("name bar", "over a clip of a person: names, places, spoken words"),
    ("callout", "point at a detail, set two numbers against each other"),
    ("data", "charts that move"),
    ("app", "phones, search fields, terminals, posts"),
    ("change", "from one scene to the next"),
    ("end", "the last picture"),
];

const STAGE: &str = "<scene id=\"over-NAME\" duration=\"4s\" style=\"padding: 0px; background: linear-gradient(160deg, #6f8d98, #2b3840)\">\n  <svg decorative viewBox=\"0 0 1000 1000\" style=\"position: absolute; left: calc(50vw - 50fu); bottom: 0px; width: 100fu; height: 100fu\"><circle cx=\"500\" cy=\"{430 + 6*sin(t)}\" r=\"130\" fill=\"#d9a27c\"/><path d=\"M240 1000C240 700 360 610 500 610C640 610 760 700 760 1000Z\" fill=\"#c9d2d4\"/></svg>\n";

pub fn all() -> impl Iterator<Item = Piece> {
    TEXT.split("\n= ").filter_map(|b| {
        let (head, code) = b.trim_start_matches("= ").split_once('\n')?;
        let mut h = head.splitn(3, " | ");
        Some(Piece { name: h.next()?, kind: h.next()?, when: h.next()?, code: code.trim() })
    })
}

pub fn one(name: &str) -> Option<Piece> {
    all().find(|p| p.name == name)
}

fn kind(word: &str) -> Option<&'static str> {
    let w = word.to_lowercase();
    let w = match w.trim_end_matches('s') {
        "lower third" | "lowerthird" | "name" | "namebar" | "lower-third" | "caption" => "name bar",
        "chart" | "graph" | "diagram" => "data",
        "transition" | "wipe" => "change",
        "ending" | "outro" | "cta" | "close" => "end",
        "intro" | "opening" | "headline" => "title",
        "ui" | "screen" | "phone" => "app",
        x => x,
    };
    KINDS.iter().map(|k| k.0).find(|k| *k == w)
}

pub fn found(words: &str) -> Vec<Piece> {
    if let Some(k) = kind(words) {
        return all().filter(|p| p.kind == k).collect();
    }
    let words: Vec<String> = words.to_lowercase().split_whitespace().map(String::from).collect();
    all().filter(|p| words.iter().all(|w| p.name.contains(w.as_str()) || p.when.to_lowercase().contains(w.as_str()))).collect()
}

pub fn film(words: &str) -> Option<String> {
    let pieces = if let Some(p) = one(words) { vec![p] } else { found(words) };
    if pieces.is_empty() {
        return None;
    }
    let scenes: Vec<String> = pieces.iter().map(|p| if p.code.starts_with("<scene") { p.code.to_string() } else { format!("{}{}\n</scene>", STAGE.replace("NAME", p.name), p.code) }).collect();
    Some(format!("<film width=\"1080\" height=\"1920\" fps=\"30\">\n{}\n</film>", scenes.join("\n")))
}

pub fn list(pieces: &[Piece]) -> String {
    pieces.iter().map(|p| format!("  {:<16} {}\n", p.name, p.when)).collect()
}
