use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
};

#[derive(Clone, PartialEq, Debug)]
enum What {
    File(String),
    Words(String, Look),
    Colour(String),
}

#[derive(Clone, PartialEq, Debug, Default)]
struct Look {
    size: Option<f64>,
    colour: Option<String>,
    font: Option<String>,
    bold: bool,
    align: Option<String>,
    at: Option<(f64, f64)>,
}

#[derive(Clone, Debug)]
struct Item {
    name: String,
    what: What,
    sound: bool,
    track: i64,
    start: f64,
    end: f64,
    skip: f64,
    speed: f64,
    volume: f64,
    scale: (f64, f64),
    pos: (f64, f64),
    turn: f64,
    seen: f64,
    fit: &'static str,
    melt: f64,
    fades: (f64, f64),
    tail: f64,
}

impl Item {
    fn new(name: &str, what: What, track: i64, start: f64, end: f64) -> Item {
        Item { name: name.into(), what, sound: false, track, start, end, skip: 0.0, speed: 1.0, volume: 1.0, scale: (1.0, 1.0), pos: (0.0, 0.0), turn: 0.0, seen: 1.0, fit: "contain", melt: 0.0, fades: (0.0, 0.0), tail: 0.0 }
    }
}

#[derive(Default)]
struct Cut {
    name: String,
    size: Option<(f64, f64)>,
    fps: Option<f64>,
    items: Vec<Item>,
    marks: Vec<(f64, String)>,
    lost: BTreeMap<String, usize>,
    notes: Vec<String>,
}

impl Cut {
    fn lose(&mut self, what: impl Into<String>) {
        *self.lost.entry(what.into()).or_default() += 1;
    }

    fn nest(&mut self, inner: Cut, track: i64, start: f64, from: f64, long: f64, volume: f64) {
        for mut i in inner.items {
            let (a, b) = (i.start.max(from), i.end.min(from + long));
            if b - a < 1e-6 {
                continue;
            }
            i.skip += (a - i.start) * i.speed;
            i.start = start + a - from;
            i.end = start + b - from;
            i.track = track * 100 + i.track;
            i.volume *= volume;
            self.items.push(i);
        }
        inner.lost.into_iter().for_each(|(k, n)| *self.lost.entry(k).or_default() += n);
    }
}

pub fn is(file: &str) -> bool {
    let f = file.to_ascii_lowercase();
    f.ends_with(".otio") || f.ends_with(".fcpxml") || f.ends_with(".fcpxmld") || f.ends_with(".edl") || f.ends_with(".xml") && std::fs::read_to_string(file).is_ok_and(|t| t.contains("<xmeml") || t.contains("<fcpxml"))
}

fn db(v: f64) -> f64 {
    if v <= -90.0 { 0.0 } else { 10f64.powf(v / 20.0) }
}

fn plain(url: &str) -> String {
    let rest = url.strip_prefix("file://").map_or(url, |r| r.strip_prefix("localhost").unwrap_or(r));
    let mut out = vec![];
    let b = rest.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match (b[i], rest.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    let s = String::from_utf8_lossy(&out).to_string();
    let drive = s.strip_prefix('/').filter(|r| r.as_bytes().get(1) == Some(&b':') && r.as_bytes()[0].is_ascii_alphabetic());
    drive.map_or(s.clone(), str::to_string)
}

fn hex(r: f64, g: f64, b: f64) -> String {
    let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(r), c(g), c(b))
}

mod otio {
    use super::*;

    fn sec(v: &Value) -> Option<f64> {
        let rate = v["rate"].as_f64().filter(|r| *r > 0.0)?;
        v["value"].as_f64().map(|x| x / rate)
    }

    fn kind(v: &Value) -> &str {
        v["OTIO_SCHEMA"].as_str().unwrap_or("").split('.').next().unwrap_or("")
    }

    fn media(c: &Value) -> &Value {
        let many = &c["media_references"];
        let one = many.get(c["active_media_reference_key"].as_str().unwrap_or("DEFAULT_MEDIA"));
        one.unwrap_or(&c["media_reference"])
    }

    fn long(v: &Value) -> f64 {
        if let Some(d) = sec(&v["source_range"]["duration"]) {
            return d;
        }
        match kind(v) {
            "Clip" => sec(&media(v)["available_range"]["duration"]).unwrap_or(0.0),
            "Track" => v["children"].as_array().into_iter().flatten().filter(|c| kind(c) != "Transition").map(long).sum(),
            "Stack" => v["children"].as_array().into_iter().flatten().map(long).fold(0.0, f64::max),
            _ => 0.0,
        }
    }

    pub fn read(text: &str) -> Result<Cut, String> {
        let v: Value = serde_json::from_str(text).or_else(|e| {
            let odd = ["-Infinity", "Infinity", "-Inf", "Inf", "NaN"].iter().fold(text.to_string(), |t, w| t.replace(&format!(": {w}"), ": null"));
            serde_json::from_str(&odd).map_err(|_| e)
        }).map_err(|e| format!("is not an OTIO file: {e}"))?;
        let top = match kind(&v) {
            "Timeline" => &v["tracks"],
            "SerializableCollection" => return Err("holds several timelines. Save one timeline on its own".into()),
            _ => return Err("has no timeline in it".into()),
        };
        let mut cut = Cut { name: v["name"].as_str().unwrap_or("").into(), ..Cut::default() };
        let mut rates = BTreeMap::new();
        fps(top, &mut rates);
        cut.fps = v["global_start_time"]["rate"].as_f64().or_else(|| rates.iter().max_by_key(|r| r.1).map(|r| *r.0 as f64 / 1000.0));
        size(&v, &mut cut);
        stack(top, &mut cut);
        Ok(cut)
    }

    fn fps(v: &Value, all: &mut BTreeMap<u64, usize>) {
        if let Some(r) = v["source_range"]["duration"]["rate"].as_f64().filter(|r| (10.0..=120.0).contains(r)) {
            *all.entry((r * 1000.0).round() as u64).or_default() += 1;
        }
        v["children"].as_array().into_iter().flatten().for_each(|c| fps(c, all));
    }

    fn resolve(e: &Value, x: &mut Item, cut: &mut Cut) -> bool {
        let m = &e["metadata"]["Resolve_OTIO"];
        let Some(name) = m["Effect Name"].as_str() else { return false };
        if m["Enabled"].as_bool() == Some(false) {
            return true;
        }
        let known = ["Transform", "Composite", "Fairlight Clip Volume and Fades"].contains(&name);
        let quiet = ["Cropping", "Dynamic Zoom", "Lens Correction", "Retime and Scaling", "Video Faders", "Fairlight Equaliser Band", "Fairlight Clip Pan", "Fairlight Clip Pitch", "Fairlight Clip Equaliser"].contains(&name);
        let mut changed = false;
        for p in m["Parameters"].as_array().into_iter().flatten() {
            let mut keys: Vec<(i64, f64)> = p["Key Frames"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.parse().ok()?, v["Value"].as_f64()?))).collect();
            keys.sort_by_key(|k| k.0);
            let id = p["Parameter ID"].as_str().unwrap_or("");
            let v = match (id, keys.first()) {
                ("opacity" | "volume", Some(_)) => keys.iter().map(|k| k.1).fold(f64::MIN, f64::max),
                (_, Some(k)) => k.1,
                _ => p["Parameter Value"].as_f64().unwrap_or(0.0),
            };
            changed |= p["Parameter Value"] != p["Default Parameter Value"] && id != "eq band index";
            if known && keys.len() > 1 {
                cut.lose(format!("keyframes of \"{id}\", one value stays"));
            }
            match id {
                "transformationZoomX" => x.scale.0 = v,
                "transformationZoomY" => x.scale.1 = v,
                "transformationPan" => x.pos.0 = v / 10.8,
                "transformationTilt" => x.pos.1 = v / 10.8,
                "transformationRotationAngle" => x.turn = -v,
                "opacity" => x.seen = v / 100.0,
                "volume" => x.volume = db(v),
                _ => {}
            }
        }
        if !known && (changed || !quiet) {
            cut.lose(format!("effect \"{name}\""));
        }
        true
    }

    fn size(v: &Value, cut: &mut Cut) {
        let Some(m) = v["metadata"].as_object() else { return };
        for x in m.values() {
            let n = |k: &str| x[k].as_f64().or_else(|| x[k].as_str().and_then(|s| s.parse().ok()));
            if let (Some(w), Some(h)) = (n("width"), n("height")) {
                cut.size = Some((w, h));
            }
        }
    }

    fn stack(v: &Value, cut: &mut Cut) {
        let (mut up, mut down) = (0, 0);
        for t in v["children"].as_array().into_iter().flatten() {
            let sound = t["kind"].as_str() == Some("Audio");
            let n = if sound {
                down -= 1;
                down
            } else {
                up += 1;
                up
            };
            if t["enabled"].as_bool() == Some(false) {
                cut.lose("track that is switched off");
                continue;
            }
            if kind(t) == "Track" { track(t, n, sound, cut) } else { place(t, n, false, 0.0, cut) }
        }
    }

    fn track(t: &Value, n: i64, sound: bool, cut: &mut Cut) {
        let all: Vec<&Value> = t["children"].as_array().into_iter().flatten().collect();
        let mut at = -sec(&t["source_range"]["start_time"]).unwrap_or(0.0);
        for (i, c) in all.iter().enumerate() {
            if kind(c) == "Transition" {
                continue;
            }
            let first = cut.items.len();
            place(c, n, sound, at, cut);
            let side = |k: Option<usize>| k.and_then(|k| all.get(k)).filter(|t| kind(t) == "Transition");
            let (before, after) = (side(i.checked_sub(1)), side(Some(i + 1)));
            let span = |t: &Value| (sec(&t["in_offset"]).unwrap_or(0.0), sec(&t["out_offset"]).unwrap_or(0.0));
            let far = |k: Option<usize>| k.and_then(|k| all.get(k)).is_some_and(|c| !matches!(kind(c), "Gap" | "Transition" | ""));
            for x in cut.items[first..].iter_mut() {
                if let Some((a, b)) = before.map(|t| span(t)) {
                    if far(i.checked_sub(2)) {
                        join(x, a, a + b, true);
                    } else {
                        x.fades.0 = b.max(a);
                    }
                }
                if let Some((a, b)) = after.map(|t| span(t)) {
                    if far(Some(i + 2)) {
                        join(x, b, 0.0, false);
                    } else {
                        x.fades.1 = a.max(b);
                    }
                }
            }
            if let Some(t) = before && !sound && !t["transition_type"].as_str().unwrap_or("SMPTE_Dissolve").to_lowercase().contains("dissolve") {
                cut.lose(format!("transition \"{}\", shown as a dissolve", t["name"].as_str().filter(|n| !n.is_empty()).or(t["transition_type"].as_str()).unwrap_or("?")));
            }
            for m in c["markers"].as_array().into_iter().flatten() {
                if let Some(s) = sec(&m["marked_range"]["start_time"]) {
                    let from = sec(&c["source_range"]["start_time"]).unwrap_or(0.0);
                    cut.marks.push((at + s - from, m["name"].as_str().unwrap_or("").into()));
                }
            }
            at += long(c);
        }
        for m in t["markers"].as_array().into_iter().flatten() {
            if let Some(s) = sec(&m["marked_range"]["start_time"]) {
                cut.marks.push((s, m["name"].as_str().unwrap_or("").into()));
            }
        }
    }

    fn place(c: &Value, n: i64, sound: bool, at: f64, cut: &mut Cut) {
        let d = long(c);
        let name = c["name"].as_str().unwrap_or("");
        if c["enabled"].as_bool() == Some(false) {
            return cut.lose("clip that is switched off");
        }
        match kind(c) {
            "Gap" | "" => {}
            "Stack" | "Track" => {
                let mut inner = Cut::default();
                if kind(c) == "Stack" { stack(c, &mut inner) } else { track(c, 1, sound, &mut inner) }
                cut.nest(inner, n, at, sec(&c["source_range"]["start_time"]).unwrap_or(0.0), d, 1.0);
            }
            "Clip" => {
                let m = media(c);
                let what = match m["target_url"].as_str() {
                    Some(u) => What::File(plain(u)),
                    None if kind(m) == "GeneratorReference" => return cut.lose(format!("generator \"{}\"", m["generator_kind"].as_str().unwrap_or(name))),
                    None => What::File(name.to_string()),
                };
                let mut x = Item::new(name, what, n, at, at + d);
                x.sound = sound;
                x.skip = sec(&c["source_range"]["start_time"]).map_or(0.0, |s| s - sec(&m["available_range"]["start_time"]).unwrap_or(0.0));
                for e in c["effects"].as_array().into_iter().flatten() {
                    if resolve(e, &mut x, cut) {
                        continue;
                    }
                    match kind(e) {
                        "FreezeFrame" => x.speed = 0.0,
                        "LinearTimeWarp" => x.speed = e["time_scalar"].as_f64().unwrap_or(1.0),
                        _ => {
                            let k = e["effect_name"].as_str().filter(|n| !n.is_empty()).or(e["name"].as_str()).unwrap_or("?").to_string();
                            if !k.is_empty() {
                                cut.lose(format!("effect \"{k}\""));
                            }
                        }
                    }
                }
                cut.items.push(x);
            }
            k => cut.lose(k.to_string()),
        }
    }
}

fn join(x: &mut Item, by: f64, melt: f64, front: bool) {
    if front {
        x.start -= by;
        x.skip -= by * x.speed;
        x.melt = melt;
    } else {
        x.end += by;
        x.tail = by;
    }
}

mod edl {
    use super::*;

    fn frames(t: &str) -> Option<(u32, u32)> {
        let p: Vec<u32> = t.split([':', ';', '.']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let [h, m, s, f] = p[..] else { return None };
        Some((h * 3600 + m * 60 + s, f))
    }

    pub fn read(text: &str) -> Result<Cut, String> {
        let mut cut = Cut::default();
        let mut most = 0;
        type Row = (Item, [(u32, u32); 4], Option<f64>, String);
        let mut rows: Vec<Row> = vec![];
        for l in text.lines().map(str::trim) {
            let w: Vec<&str> = l.split_whitespace().collect();
            if let Some(t) = l.strip_prefix("TITLE:") {
                cut.name = t.trim().into();
            } else if let Some(n) = l.trim_start_matches(['*', ' ']).strip_prefix("FROM CLIP NAME:").or_else(|| l.trim_start_matches(['*', ' ']).strip_prefix("SOURCE FILE:")).or_else(|| l.trim_start_matches(['*', ' ']).strip_prefix("TO CLIP NAME:")) {
                if let Some(r) = rows.last_mut() {
                    r.0.name = n.trim().into();
                    r.0.what = What::File(n.trim().into());
                }
            } else if w.first() == Some(&"M2") {
                if let (Some(r), Some(v)) = (rows.last_mut(), w.iter().skip(1).find_map(|x| x.parse::<f64>().ok().filter(|_| x.contains('.') || x.starts_with('-')))) {
                    r.2 = Some(v);
                }
            } else if w.len() >= 8 && w[0].chars().all(|c| c.is_ascii_digit()) {
                let Some(t) = w[w.len() - 4..].iter().map(|t| frames(t)).collect::<Option<Vec<_>>>() else { continue };
                most = t.iter().map(|x| x.1).fold(most, u32::max);
                let mut i = Item::new(w[1], if w[1] == "BL" { What::Colour("#000000".into()) } else { What::File(w[1].into()) }, if w[2].starts_with('A') { -1 } else { 1 }, 0.0, 0.0);
                i.sound = w[2].starts_with('A') && !w[2].contains('V') && w[2] != "AA/V";
                if let Some(d) = (w[3] != "C").then(|| w[4].parse::<f64>().ok()).flatten() {
                    i.melt = d;
                    if w[3] != "D" {
                        cut.lose(format!("wipe {}, shown as a dissolve", w[3]));
                    }
                }
                rows.push((i, [t[0], t[1], t[2], t[3]], None, w[2].into()));
            } else if l.starts_with('*') && l.to_uppercase().contains("LOC:") {
                cut.lose("marker");
            }
        }
        let fps = if most >= 30 { 60.0 } else if most >= 25 { 30.0 } else if most == 24 { 25.0 } else { 24.0 };
        if rows.is_empty() {
            return Err("has no edit in it".into());
        }
        cut.fps = Some(fps);
        cut.notes.push(format!("an .edl does not say how many frames a second has. The numbers in it fit {fps}. If that is wrong, export .otio, .fcpxml or .xml instead"));
        let s = |t: (u32, u32)| t.0 as f64 + t.1 as f64 / fps;
        let zero = rows.iter().map(|r| s(r.1[2])).fold(f64::MAX, f64::min);
        for (mut i, t, m2, way) in rows {
            (i.start, i.end, i.skip) = (s(t[2]) - zero, s(t[3]) - zero, s(t[0]));
            i.melt /= fps;
            i.speed = m2.map_or(1.0, |v| v / fps);
            if i.end - i.start < 1e-6 {
                continue;
            }
            if i.melt > 0.0 && let Some(b) = cut.items.iter_mut().rev().find(|b| b.track == i.track && (b.end - i.start).abs() < 1e-3) {
                b.end += i.melt;
                if i.what == What::Colour("#000000".into()) {
                    b.fades.1 = i.melt;
                } else {
                    b.tail = i.melt;
                }
            }
            i.volume = if i.sound || way.contains('B') || way.contains("/V") { 1.0 } else { 0.0 };
            if !matches!(i.what, What::Colour(_)) {
                cut.items.push(i);
            }
        }
        Ok(cut)
    }
}

type Tag<'a, 'b> = roxmltree::Node<'a, 'b>;

fn kid<'a, 'b>(n: Tag<'a, 'b>, name: &str) -> Option<Tag<'a, 'b>> {
    n.children().find(|c| c.has_tag_name(name))
}

fn word(n: Tag, name: &str) -> Option<String> {
    kid(n, name).and_then(|c| c.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

fn number(n: Tag, name: &str) -> Option<f64> {
    word(n, name).and_then(|t| t.parse().ok())
}

mod premiere {
    use super::*;

    fn rate(n: Tag) -> Option<f64> {
        let r = kid(n, "rate")?;
        let t = number(r, "timebase").filter(|t| *t > 0.0)?;
        Some(if word(r, "ntsc").is_some_and(|x| x.eq_ignore_ascii_case("true")) { t * 1000.0 / 1001.0 } else { t })
    }

    pub fn read(doc: &roxmltree::Document) -> Result<Cut, String> {
        let all: Vec<Tag> = doc.descendants().filter(|n| n.has_tag_name("sequence") && !n.ancestors().skip(1).any(|a| a.has_tag_name("clipitem"))).filter(|n| kid(*n, "media").is_some()).collect();
        let s = all.iter().max_by_key(|s| s.descendants().filter(|n| n.has_tag_name("clipitem")).count()).ok_or("has no sequence in it")?;
        let mut cut = sequence(*s, doc);
        if all.len() > 1 {
            cut.notes.push(format!("there are {} sequences in the file. This is \"{}\", the one with the most clips", all.len(), cut.name));
        }
        Ok(cut)
    }

    fn sequence(s: Tag, doc: &roxmltree::Document) -> Cut {
        let mut cut = Cut { name: word(s, "name").unwrap_or_default(), fps: rate(s), ..Cut::default() };
        let fps = cut.fps.unwrap_or(25.0);
        let Some(media) = kid(s, "media") else { return cut };
        if let Some(v) = kid(media, "video") {
            cut.size = kid(v, "format").and_then(|f| kid(f, "samplecharacteristics")).and_then(|c| Some((number(c, "width")?, number(c, "height")?)));
            v.children().filter(|t| t.has_tag_name("track")).enumerate().for_each(|(i, t)| track(t, i as i64 + 1, fps, false, doc, &mut cut));
        }
        if let Some(a) = kid(media, "audio") {
            a.children().filter(|t| t.has_tag_name("track")).enumerate().for_each(|(i, t)| track(t, -(i as i64) - 1, fps, true, doc, &mut cut));
        }
        for m in s.children().filter(|m| m.has_tag_name("marker")) {
            cut.marks.push((number(m, "in").unwrap_or(0.0) / fps, word(m, "name").or(word(m, "comment")).unwrap_or_default()));
        }
        cut
    }

    fn off(n: Tag) -> bool {
        word(n, "enabled").is_some_and(|e| e.eq_ignore_ascii_case("false"))
    }

    fn track(t: Tag, n: i64, fps: f64, sound: bool, doc: &roxmltree::Document, cut: &mut Cut) {
        if off(t) {
            return cut.lose("track that is switched off");
        }
        let all: Vec<Tag> = t.children().filter(|c| c.is_element() && matches!(c.tag_name().name(), "clipitem" | "generatoritem" | "transitionitem")).collect();
        let span = |x: Option<&Tag>| x.filter(|x| x.has_tag_name("transitionitem")).and_then(|x| Some((number(*x, "start")?, number(*x, "end")?)));
        for (i, c) in all.iter().enumerate() {
            if c.has_tag_name("transitionitem") {
                let name = kid(*c, "effect").and_then(|e| word(e, "name")).unwrap_or("?".into());
                if !sound && !name.to_lowercase().contains("dissolve") && !name.to_lowercase().contains("fade") {
                    cut.lose(format!("transition \"{name}\", shown as a dissolve"));
                }
                continue;
            }
            if off(*c) {
                cut.lose("clip that is switched off");
                continue;
            }
            let (before, after) = (span(i.checked_sub(1).and_then(|k| all.get(k))), span(all.get(i + 1)));
            let near = |k: Option<usize>, side: &str| k.and_then(|k| all.get(k)).is_some_and(|x| !x.has_tag_name("transitionitem") && number(*x, side) == Some(-1.0));
            let (a, b) = (number(*c, "start").unwrap_or(0.0), number(*c, "end").unwrap_or(0.0));
            let start = if a < 0.0 { before.map_or(0.0, |t| t.0) } else { a };
            let end = if b < 0.0 { after.map_or(start, |t| t.1) } else { b };
            if end <= start {
                continue;
            }
            let from = number(*c, "in").unwrap_or(0.0);
            let name = word(*c, "name").unwrap_or_default();
            if let Some(inner) = kid(*c, "sequence") {
                let full = if kid(inner, "media").is_some() { Some(inner) } else { inner.attribute("id").and_then(|id| doc.descendants().find(|x| x.has_tag_name("sequence") && x.attribute("id") == Some(id) && kid(*x, "media").is_some())) };
                if let Some(q) = full && !sound && !c.ancestors().any(|x| x == q) {
                    let q = sequence(q, doc);
                    cut.nest(q, n, start / fps, from / fps, (end - start) / fps, 1.0);
                }
                continue;
            }
            let (words, look) = title(*c);
            let what = if c.has_tag_name("generatoritem") || words.is_some() && kid(*c, "file").is_none() {
                match words {
                    Some(w) => What::Words(w, look),
                    None => {
                        cut.lose(format!("generator \"{name}\""));
                        continue;
                    }
                }
            } else {
                let f = kid(*c, "file");
                let full: Option<String> = f.and_then(|f| word(f, "pathurl")).or_else(|| f.and_then(|f| f.attribute("id")).and_then(|id| doc.descendants().find(|x| x.has_tag_name("file") && x.attribute("id") == Some(id) && kid(*x, "pathurl").is_some()).and_then(|x| word(x, "pathurl"))));
                What::File(full.map_or(name.clone(), |u| plain(&u)))
            };
            let mut x = Item::new(&name, what, n, start / fps, end / fps);
            x.fit = "none";
            x.sound = sound;
            x.skip = from / rate(*c).unwrap_or(fps);
            if let Some((p, q)) = before {
                if a < 0.0 && near(i.checked_sub(2), "end") { x.melt = (q - p) / fps } else { x.fades.0 = (q - p) / fps }
            }
            if let Some((p, q)) = after && !near(Some(i + 2), "start") {
                x.fades.1 = (q - p) / fps;
            }
            effects(*c, &mut x, cut);
            if sound && cut.items.iter().any(|o| o.sound && o.track != x.track && o.what == x.what && (o.start - x.start).abs() < 0.02 && (o.skip - x.skip).abs() < 0.02) {
                continue;
            }
            cut.items.push(x);
        }
    }

    fn params(e: Tag) -> HashMap<String, (String, bool)> {
        e.children().filter(|p| p.has_tag_name("parameter")).filter_map(|p| {
            let v = kid(p, "value").or_else(|| kid(p, "keyframe").and_then(|k| kid(k, "value")))?;
            let text = if kid(v, "horiz").is_some() { format!("{} {}", word(v, "horiz")?, word(v, "vert")?) } else if kid(v, "red").is_some() { hex(number(v, "red")? / 255.0, number(v, "green")? / 255.0, number(v, "blue")? / 255.0) } else { v.text()?.trim().to_string() };
            Some((word(p, "parameterid")?.to_lowercase(), (text, p.children().filter(|k| k.has_tag_name("keyframe")).count() > 1)))
        }).collect()
    }

    fn title(c: Tag) -> (Option<String>, Look) {
        for e in c.children().filter(|x| x.has_tag_name("effect")).chain(c.children().filter(|x| x.has_tag_name("filter")).filter_map(|f| kid(f, "effect"))) {
            let p = params(e);
            if let Some((t, _)) = p.get("str") {
                let look = Look { size: p.get("fontsize").and_then(|v| v.0.parse().ok()), colour: p.get("fontcolor").map(|v| v.0.clone()), font: p.get("fontname").map(|v| v.0.clone()), ..Look::default() };
                return (Some(t.replace('\r', "\n")), look);
            }
        }
        (None, Look::default())
    }

    fn effects(c: Tag, x: &mut Item, cut: &mut Cut) {
        for e in c.children().filter(|f| f.has_tag_name("filter")).filter(|f| !off(*f)).filter_map(|f| kid(f, "effect")) {
            let (id, name) = (word(e, "effectid").unwrap_or_default().to_lowercase(), word(e, "name").unwrap_or_default());
            let p = params(e);
            let get = |k: &str| p.get(k).and_then(|v| v.0.parse::<f64>().ok());
            match id.as_str() {
                "basic" => {
                    let s = get("scale").unwrap_or(100.0) / 100.0;
                    x.scale = (s, s);
                    x.turn = get("rotation").unwrap_or(0.0);
                    if let Some((h, v)) = p.get("center").and_then(|v| v.0.split_once(' ').and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)))) {
                        x.pos = (h, v);
                    }
                }
                "opacity" => x.seen = get("opacity").unwrap_or(100.0) / 100.0,
                "audiolevels" => x.volume = get("level").unwrap_or(1.0),
                "audiopan" => {}
                "timeremap" => {
                    x.speed = get("speed").unwrap_or(100.0) / 100.0;
                    if p.get("reverse").is_some_and(|v| v.0.eq_ignore_ascii_case("true")) {
                        x.speed = -x.speed;
                    }
                    if p.get("variablespeed").is_some_and(|v| v.0 == "1") {
                        cut.lose("speed that changes in a clip, its average is used");
                    }
                }
                "crop" if ["left", "right", "top", "bottom"].iter().all(|k| get(k).unwrap_or(0.0) == 0.0) => {}
                _ => cut.lose(format!("effect \"{name}\"")),
            }
            if p.values().any(|v| v.1) && matches!(id.as_str(), "basic" | "opacity" | "audiolevels") {
                cut.lose(format!("keyframes of \"{name}\", the first value stays"));
            }
        }
    }
}

mod finalcut {
    use super::*;

    fn time(t: &str) -> Option<f64> {
        let t = t.trim().strip_suffix('s')?;
        match t.split_once('/') {
            Some((a, b)) => Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok().filter(|b| *b != 0.0)?),
            None => t.parse().ok(),
        }
    }

    fn at(n: Tag, k: &str) -> Option<f64> {
        n.attribute(k).and_then(time)
    }

    struct Room<'a, 'b> {
        res: HashMap<&'a str, Tag<'a, 'b>>,
        lane: i64,
    }

    pub fn read(doc: &roxmltree::Document) -> Result<Cut, String> {
        let res = doc.descendants().filter(|n| n.has_tag_name("resources")).flat_map(|r| r.children()).filter_map(|n| Some((n.attribute("id")?, n))).collect();
        let room = Room { res, lane: 0 };
        let all: Vec<Tag> = doc.descendants().filter(|n| n.has_tag_name("sequence") && !n.ancestors().any(|a| a.has_tag_name("resources"))).collect();
        let s = all.iter().max_by_key(|s| s.descendants().filter(|n| n.has_attribute("ref")).count()).ok_or("has no project with a sequence in it")?;
        let mut cut = sequence(*s, &room);
        cut.name = s.parent().and_then(|p| p.attribute("name")).unwrap_or("").into();
        if all.len() > 1 {
            cut.notes.push(format!("there are {} projects in the file. This is \"{}\", the one with the most clips", all.len(), cut.name));
        }
        Ok(cut)
    }

    fn sequence(s: Tag, room: &Room) -> Cut {
        let mut cut = Cut::default();
        if let Some(f) = s.attribute("format").and_then(|f| room.res.get(f)) {
            let n = |k: &str| f.attribute(k).and_then(|v| v.parse::<f64>().ok());
            cut.size = n("width").zip(n("height"));
            cut.fps = at(*f, "frameDuration").filter(|d| *d > 0.0).map(|d| 1.0 / d);
        }
        if let Some(p) = kid(s, "spine") {
            spine(p, at(s, "tcStart").unwrap_or(0.0), 0.0, room.lane, room, &mut cut);
        }
        cut
    }

    fn story(n: &Tag) -> bool {
        matches!(n.tag_name().name(), "asset-clip" | "clip" | "video" | "audio" | "title" | "gap" | "sync-clip" | "ref-clip" | "mc-clip" | "audition")
    }

    fn spine(p: Tag, zero: f64, start: f64, lane: i64, room: &Room, cut: &mut Cut) {
        let all: Vec<Tag> = p.children().filter(|n| story(n) || n.has_tag_name("transition")).collect();
        let mut now = start;
        for (i, n) in all.iter().enumerate() {
            let from = at(*n, "offset").map_or(now, |o| start + o - zero);
            if n.has_tag_name("transition") {
                let name = n.attribute("name").unwrap_or("Cross Dissolve");
                if !name.to_lowercase().contains("dissolve") {
                    cut.lose(format!("transition \"{name}\", shown as a dissolve"));
                }
                continue;
            }
            let first = cut.items.len();
            let long = place(*n, from, lane, room, cut);
            let side = |k: Option<usize>| k.and_then(|k| all.get(k)).filter(|t| t.has_tag_name("transition")).and_then(|t| Some((at(*t, "offset").map(|o| start + o - zero)?, at(*t, "duration")?)));
            let near = |k: Option<usize>| k.and_then(|k| all.get(k)).is_some_and(|x| story(x) && !x.has_tag_name("gap"));
            for x in cut.items[first..].iter_mut().filter(|x| x.track == lane || x.track < 0) {
                if let Some((o, d)) = side(i.checked_sub(1)) && (x.start - from).abs() < 1e-3 {
                    if near(i.checked_sub(2)) { join(x, from - o, d, true) } else { x.fades.0 = d }
                }
                if let Some((o, d)) = side(Some(i + 1)) && (x.end - from - long).abs() < 1e-3 {
                    if near(Some(i + 2)) { join(x, o + d - from - long, 0.0, false) } else { x.fades.1 = d }
                }
            }
            now = from + long;
        }
    }

    fn place(n: Tag, from: f64, lane: i64, room: &Room, cut: &mut Cut) -> f64 {
        if n.has_tag_name("audition") {
            return n.children().find(story).map_or(0.0, |c| place(c, from, lane, room, cut));
        }
        let asset = n.attribute("ref").and_then(|r| room.res.get(r)).copied();
        let long = at(n, "duration").or_else(|| asset.and_then(|a| at(a, "duration"))).unwrap_or(0.0);
        let own = at(n, "start").or_else(|| asset.filter(|_| !n.has_tag_name("title")).and_then(|a| at(a, "start"))).unwrap_or(0.0);
        let name = n.attribute("name").unwrap_or("");
        let on = n.attribute("enabled") != Some("0");
        if !on {
            cut.lose("clip that is switched off");
        }
        match n.tag_name().name() {
            "gap" => {}
            _ if !on => {}
            "title" => {
                let words: String = n.children().filter(|t| t.has_tag_name("text")).flat_map(|t| t.descendants()).filter(|t| t.is_text()).filter_map(|t| t.text()).collect();
                let mut look = Look::default();
                if let Some(s) = n.descendants().find(|s| s.has_tag_name("text-style") && s.has_attribute("fontSize")) {
                    look.size = s.attribute("fontSize").and_then(|v| v.parse().ok());
                    look.font = s.attribute("font").map(str::to_string);
                    look.bold = s.attribute("bold") == Some("1") || s.attribute("fontFace").is_some_and(|f| f.to_lowercase().contains("bold"));
                    look.align = s.attribute("alignment").map(str::to_string);
                    let c: Vec<f64> = s.attribute("fontColor").unwrap_or("").split_whitespace().filter_map(|v| v.parse().ok()).collect();
                    look.colour = (c.len() >= 3).then(|| hex(c[0], c[1], c[2]));
                }
                look.at = n.children().filter(|p| p.has_tag_name("param") && p.attribute("name") == Some("Position")).find_map(|p| p.attribute("value")?.split_once(' ').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))));
                if !words.trim().is_empty() {
                    let mut x = Item::new(name, What::Words(words.trim().into(), look), lane, from, from + long);
                    adjust(n, &mut x, cut);
                    cut.items.push(x);
                }
            }
            "ref-clip" => {
                if let Some(s) = asset.and_then(|a| kid(a, "sequence")) {
                    let q = sequence(s, room);
                    let mut x = Item::new(name, What::Colour(String::new()), lane, 0.0, 0.0);
                    adjust(n, &mut x, cut);
                    cut.nest(q, lane, from, own, long, x.volume);
                }
            }
            "mc-clip" => cut.lose("multicam clip"),
            "clip" | "sync-clip" => {
                for c in n.children().filter(|c| story(c) && !c.has_attribute("lane")).chain(n.children().filter(|c| c.has_tag_name("spine") && !c.has_attribute("lane")).flat_map(|s| s.children().filter(story))) {
                    let mut inner = Cut::default();
                    place(c, at(c, "offset").unwrap_or(0.0), lane, room, &mut inner);
                    let first = cut.items.len();
                    inner.items.iter_mut().for_each(|i| i.track -= lane * 100);
                    cut.nest(inner, lane, from, own, long, 1.0);
                    let mut x = Item::new(name, What::Colour(String::new()), lane, 0.0, 0.0);
                    adjust(n, &mut x, cut);
                    for i in &mut cut.items[first..] {
                        i.track = if i.sound { -1 } else { lane };
                        (i.volume, i.scale, i.pos, i.turn, i.seen, i.speed, i.fit) = (x.volume * i.volume, x.scale, x.pos, x.turn, x.seen, i.speed * x.speed, x.fit);
                    }
                }
            }
            kind => match asset {
                Some(a) if a.has_tag_name("asset") => {
                    let src = a.attribute("src").or_else(|| kid(a, "media-rep").and_then(|m| m.attribute("src"))).unwrap_or(name);
                    let mut x = Item::new(name, What::File(plain(src)), lane, from, from + long);
                    x.sound = kind == "audio" || a.attribute("hasVideo") != Some("1") && a.attribute("hasAudio") == Some("1");
                    if x.sound && x.track >= 0 {
                        x.track = -1 - lane.abs();
                    }
                    if a.attribute("hasAudio") != Some("1") || kind == "video" || n.attribute("srcEnable") == Some("video") {
                        x.volume = 0.0;
                    }
                    if x.sound {
                        x.volume = 1.0;
                    }
                    x.sound |= n.attribute("srcEnable") == Some("audio");
                    x.skip = own - at(a, "start").unwrap_or(0.0);
                    adjust(n, &mut x, cut);
                    cut.items.push(x);
                }
                Some(e) => {
                    let c = n.children().filter(|p| p.has_tag_name("param") && p.attribute("name") == Some("Color")).find_map(|p| {
                        let v: Vec<f64> = p.attribute("value")?.split_whitespace().filter_map(|v| v.parse().ok()).collect();
                        (v.len() >= 3).then(|| hex(v[0], v[1], v[2]))
                    });
                    match c {
                        Some(c) => cut.items.push(Item::new(name, What::Colour(c), lane, from, from + long)),
                        None => cut.lose(format!("generator \"{}\"", e.attribute("name").unwrap_or(name))),
                    }
                }
                None => cut.lose(format!("clip \"{name}\" without a file")),
            },
        }
        for c in n.children() {
            if let Some(l) = c.attribute("lane").and_then(|l| l.parse::<i64>().ok()) {
                let when = from + at(c, "offset").unwrap_or(own) - own;
                if c.has_tag_name("spine") { spine(c, 0.0, when, l, room, cut) } else if story(&c) { place(c, when, l, room, cut); }
            } else if c.has_tag_name("marker") || c.has_tag_name("chapter-marker") {
                cut.marks.push((from + at(c, "start").unwrap_or(own) - own, c.attribute("value").unwrap_or("").into()));
            }
        }
        long
    }

    fn adjust(n: Tag, x: &mut Item, cut: &mut Cut) {
        for a in n.children().filter(|a| a.is_element()) {
            let pair = |k: &str| a.attribute(k).and_then(|v| v.split_once(' ')).and_then(|(p, q)| Some((p.parse::<f64>().ok()?, q.parse::<f64>().ok()?)));
            let moving = a.descendants().any(|k| k.has_tag_name("keyframe"));
            match a.tag_name().name() {
                "adjust-transform" => {
                    x.scale = pair("scale").unwrap_or((1.0, 1.0));
                    x.pos = pair("position").unwrap_or((0.0, 0.0));
                    x.turn = -a.attribute("rotation").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
                }
                "adjust-blend" => x.seen = a.attribute("amount").and_then(|v| v.parse().ok()).unwrap_or(1.0),
                "adjust-volume" => x.volume *= a.attribute("amount").and_then(|v| v.trim_end_matches("dB").parse().ok()).map_or(1.0, db),
                "adjust-conform" => x.fit = match a.attribute("type") {
                    Some("fill") => "cover",
                    Some("none") => "none",
                    _ => "contain",
                },
                "timeMap" => {
                    let p: Vec<(f64, f64)> = a.children().filter(|t| t.has_tag_name("timept")).filter_map(|t| Some((at(t, "time")?, at(t, "value")?))).collect();
                    if let (Some(f), Some(l)) = (p.first(), p.last()) && l.0 > f.0 {
                        x.speed = (l.1 - f.1) / (l.0 - f.0);
                        x.skip = f.1 + (x.skip - f.0) * x.speed;
                    }
                    if p.len() > 2 {
                        cut.lose("speed that changes in a clip, its average is used");
                    }
                }
                k @ ("adjust-crop" | "filter-video" | "filter-audio" | "adjust-corners" | "adjust-stabilization" | "adjust-colorConform") => cut.lose(match a.attribute("name") {
                    Some(name) => format!("effect \"{name}\""),
                    None => format!("effect \"{}\"", k.trim_start_matches("adjust-").trim_start_matches("filter-")),
                }),
                _ => {}
            }
            if moving && a.tag_name().name().starts_with("adjust-") {
                cut.lose(format!("keyframes of \"{}\"", a.tag_name().name().trim_start_matches("adjust-")));
            }
        }
    }
}

fn edges(file: &Path) -> String {
    let end = file.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
    if end == "fcpxmld" { "fcpxml".into() } else { end }
}

fn tick(t: &str, fps: f64) -> Option<f64> {
    let p: Vec<f64> = t.trim().trim_end_matches(',').split([':', ';']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [h, m, s, f] = p[..] else { return None };
    Some(h * 3600.0 + m * 60.0 + s + f / fps)
}

fn read(file: &Path) -> Result<Cut, String> {
    let named = |m: String| format!("{} {m}", file.display());
    let at = if file.is_dir() { file.join("Info.fcpxml") } else { file.to_path_buf() };
    let text = std::fs::read(&at).map_err(|e| named(format!("can't be read: {e}")))?;
    let text = String::from_utf8_lossy(&text).trim_start_matches('\u{feff}').to_string();
    let end = at.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase());
    match end.as_str() {
        "otio" => otio::read(&text),
        "edl" => edl::read(&text),
        _ => {
            let way = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
            let doc = roxmltree::Document::parse_with_options(&text, way).map_err(|e| named(format!("is not whole: {e}")))?;
            if doc.root_element().has_tag_name("fcpxml") { finalcut::read(&doc) } else { premiere::read(&doc) }
        }
    }.map_err(named)
}

const FILMED: [&str; 18] = ["mp4", "mov", "m4v", "webm", "mkv", "avi", "mxf", "mts", "m2ts", "ts", "mpg", "mpeg", "wmv", "flv", "3gp", "ogv", "dv", "vob"];

fn media(p: &Path) -> bool {
    kinds(p) != "video" || p.extension().is_some_and(|e| FILMED.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
}

fn kinds(p: &Path) -> &'static str {
    match p.extension().map_or(String::new(), |e| e.to_string_lossy().to_ascii_lowercase()).as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" => "picture",
        "wav" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "aif" | "aiff" | "opus" => "sound",
        _ => "video",
    }
}

struct Files {
    home: PathBuf,
    from: PathBuf,
    around: HashMap<String, PathBuf>,
    known: HashMap<String, Option<String>>,
    names: BTreeSet<String>,
    copied: usize,
    bytes: u64,
}

impl Files {
    fn new(home: &Path, from: &Path) -> Files {
        let mut around = HashMap::new();
        let mut look = vec![(from.to_path_buf(), 0)];
        while let Some((d, deep)) = look.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten().take(4000) {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if p.is_dir() {
                    if deep < 3 && !name.starts_with('.') && name != "node_modules" {
                        look.push((p, deep + 1));
                    }
                } else {
                    if !media(&p) {
                        continue;
                    }
                    around.entry(p.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_lowercase())).or_insert(p.clone());
                    around.insert(name.to_lowercase(), p);
                }
            }
        }
        Files { home: home.to_path_buf(), from: from.to_path_buf(), around, known: HashMap::new(), names: BTreeSet::new(), copied: 0, bytes: 0 }
    }

    fn find(&self, src: &str) -> Option<PathBuf> {
        let p = Path::new(src);
        let there = if p.is_absolute() { p.to_path_buf() } else { self.from.join(p) };
        if there.is_file() && media(&there) {
            return Some(there);
        }
        let name = src.rsplit(['/', '\\']).next().unwrap_or(src).to_lowercase();
        let stem = name.rsplit_once('.').map_or(name.as_str(), |x| x.0);
        self.around.get(&name).or_else(|| self.around.get(stem)).filter(|p| p.is_file() && media(p)).cloned()
    }

    fn take(&mut self, src: &str) -> Result<Option<String>, String> {
        if let Some(k) = self.known.get(src) {
            return Ok(k.clone());
        }
        let got = match self.find(src) {
            None => None,
            Some(p) => {
                let whole = p.canonicalize().unwrap_or(p.clone());
                let home = self.home.canonicalize().unwrap_or(self.home.clone());
                Some(match whole.strip_prefix(&home) {
                    Ok(r) => r.to_string_lossy().replace('\\', "/"),
                    Err(_) => {
                        let (stem, end) = (p.file_stem().unwrap_or_default().to_string_lossy().to_string(), p.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy())));
                        let clean = |s: &str| s.chars().map(|c| if c.is_alphanumeric() || "-_ ().".contains(c) { c } else { '-' }).collect::<String>();
                        let mut name = format!("{}{end}", clean(&stem));
                        let mut n = 2;
                        while !self.names.insert(name.to_lowercase()) {
                            name = format!("{}-{n}{end}", clean(&stem));
                            n += 1;
                        }
                        let to = self.home.join("footage").join(&name);
                        std::fs::create_dir_all(self.home.join("footage")).map_err(|e| format!("can't make the folder footage: {e}"))?;
                        let size = std::fs::metadata(&whole).map_or(0, |m| m.len());
                        if !std::fs::metadata(&to).is_ok_and(|m| m.len() == size) {
                            if to.exists() {
                                return Err(format!("{} is another file than {}. Rename one of them", to.display(), whole.display()));
                            }
                            std::fs::copy(&whole, &to).map_err(|e| format!("can't copy {}: {e}", whole.display()))?;
                            self.copied += 1;
                            self.bytes += size;
                        }
                        format!("footage/{name}")
                    }
                })
            }
        };
        self.known.insert(src.into(), got.clone());
        Ok(got)
    }
}

fn safe(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn short(v: f64) -> String {
    let t = format!("{v:.4}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" || t.is_empty() { "0".into() } else { t.into() }
}

fn stamp(s: f64) -> String {
    format!("{:02}:{:05.2}", (s / 60.0).floor() as u64, s % 60.0)
}

pub fn start(file: &Path, out: Option<&str>, size: Option<(u32, u32)>) -> Result<String, String> {
    let to = PathBuf::from(out.unwrap_or("film.html"));
    if to.exists() {
        return Err(format!("{} is already there. Give another name with -o, or remove it first", to.display()));
    }
    let mut cut = read(file)?;
    let folder = |p: &Path| p.parent().filter(|d| !d.as_os_str().is_empty()).map_or(PathBuf::from("."), Path::to_path_buf);
    let home = folder(&to);
    std::fs::create_dir_all(&home).map_err(|e| format!("can't make {}: {e}", home.display()))?;
    let mut files = Files::new(&home, &folder(file));
    let first = cut.items.iter().map(|i| i.start).fold(f64::MAX, f64::min);
    let zero = if first > 60.0 {
        cut.notes.push(format!("nothing happens in the first {} there, so the film begins with the first clip", stamp(first)));
        cut.marks.iter_mut().for_each(|m| m.0 -= first);
        first
    } else {
        first.min(0.0)
    };
    cut.items.iter_mut().for_each(|i| {
        i.start -= zero;
        i.end -= zero;
    });
    cut.items.retain(|i| i.end - i.start > 1e-3);
    if cut.items.is_empty() {
        return Err(format!("{} has no clip that can be shown or heard", file.display()));
    }
    let rate = cut.fps.unwrap_or(30.0);
    let fps = (rate.round()).clamp(10.0, 120.0);
    let frame = |t: f64| (t * fps).round() / fps;
    let mut shapes: HashMap<String, Option<(f64, f64)>> = HashMap::new();
    let (mut missing, mut found): (BTreeMap<String, usize>, HashMap<String, String>) = Default::default();
    for i in &cut.items {
        if let What::File(src) = &i.what {
            match files.take(src)? {
                Some(f) => {
                    if !i.sound && kinds(Path::new(&f)) != "sound" && !shapes.contains_key(&f) {
                        let p = home.join(&f);
                        let s = if kinds(&p) == "picture" { image::image_dimensions(&p).ok().map(|s| (s.0 as f64, s.1 as f64)) } else { crate::clip::shape(&p) };
                        shapes.insert(f.clone(), s);
                    }
                    found.insert(src.clone(), f);
                }
                None => *missing.entry(src.clone()).or_default() += 1,
            }
        }
    }
    let mut clocks: HashMap<String, (f64, f64)> = HashMap::new();
    for i in &mut cut.items {
        let What::File(src) = &i.what else { continue };
        let Some(f) = found.get(src).filter(|f| kinds(Path::new(f)) != "picture") else { continue };
        let (long, clock) = *clocks.entry(f.clone()).or_insert_with(|| {
            let p = home.join(f);
            let clock = ["stream_tags=timecode", "format_tags=timecode"].iter().find_map(|w| crate::gauge::probe(&p, "v:0", w).and_then(|t| tick(t.lines().next()?, rate)));
            (crate::sound::measure(&p).unwrap_or(0.0), clock.unwrap_or(0.0))
        });
        let real = (edges(file) == "edl").then(|| crate::clip::rate(&home.join(f))).flatten().map_or(1.0, |r| rate / r);
        let real = if (real - 1.0).abs() < 0.002 { real } else { 1.0 };
        if long > 0.0 && i.skip >= long {
            let was = i.skip;
            i.skip = if clock > 0.0 && was - clock > -0.05 && was - clock < long { (was - clock).max(0.0) } else { was % 3600.0 };
            i.skip *= real;
            if i.skip >= long {
                cut.notes.push(format!("{f} is {} long, but the cut asks for {}. Is it the right file?", stamp(long), stamp(was)));
                i.skip = 0.0;
            }
        } else {
            i.skip *= real;
        }
    }
    let shown = || cut.items.iter().filter(|i| !i.sound).find_map(|i| if let What::File(s) = &i.what { shapes.get(found.get(s)?).copied().flatten() } else { None });
    let from = cut.size.or_else(shown).unwrap_or((1920.0, 1080.0));
    let even = |v: f64| ((v / 2.0).round() * 2.0).clamp(64.0, 4096.0);
    let (w, h) = size.map_or((even(from.0), even(from.1)), |s| (s.0 as f64, s.1 as f64));
    let by = (w / from.0).min(h / from.1);
    let premiere = edges(file) == "xml";
    let total = frame(cut.items.iter().map(|i| i.end).fold(0.0, f64::max)).max(1.0 / fps);
    let mut sounds = vec![];
    let all = std::mem::take(&mut cut.items);
    let (heard, mut seen): (Vec<Item>, Vec<Item>) = all.into_iter().partition(|i| i.sound || matches!(&i.what, What::File(s) if found.get(s).is_some_and(|f| kinds(Path::new(f)) == "sound")));
    if edges(file) != "fcpxml" && !heard.is_empty() {
        seen.iter_mut().for_each(|v| v.volume = 0.0);
    } else if edges(file) != "fcpxml" && !seen.is_empty() {
        cut.notes.push("the timeline names no sound, so each clip plays its own".into());
    }
    let paired = heard.iter().any(|a| seen.iter().any(|v| v.what == a.what));
    if paired {
        seen.iter_mut().for_each(|v| v.volume = 0.0);
    }
    for a in heard {
        if let Some(v) = seen.iter_mut().find(|v| v.what == a.what && v.volume == 0.0 && a.fades == (0.0, 0.0) && a.melt + a.tail + v.melt + v.tail == 0.0 && (v.start - a.start).abs() < 0.02 && (v.end - a.end).abs() < 0.02 && (v.skip - a.skip).abs() < 0.03 && v.speed == a.speed) {
            v.volume = a.volume;
            continue;
        }
        sounds.push(a);
    }
    for v in seen.iter_mut().filter(|v| v.volume > 0.0 && v.melt + v.tail + v.fades.0 + v.fades.1 > 0.0 && matches!(&v.what, What::File(s) if found.get(s).is_some_and(|f| kinds(Path::new(f)) == "video"))) {
        sounds.push(v.clone());
        v.volume = 0.0;
    }
    sounds.sort_by(|a, b| a.start.total_cmp(&b.start));
    seen.sort_by(|a, b| a.track.cmp(&b.track).then(a.start.total_cmp(&b.start)));
    let mut cuts: Vec<f64> = seen.iter().flat_map(|i| [frame(i.start), frame(i.end)]).filter(|c| *c > 0.0 && *c < total - 1e-6).collect();
    cuts.push(0.0);
    cuts.push(total);
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    cuts.retain(|c| *c == 0.0 || *c == total || !seen.iter().any(|i| frame(i.start) < c - 1e-6 && frame(i.end) > c + 1e-6));
    let mut body = String::new();
    let mut silent = 0;
    for (n, pair) in cuts.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        body += &format!("  <scene id=\"cut-{}\" duration=\"{}s\">\n", n + 1, short(b - a));
        for i in seen.iter().filter(|i| frame(i.start) >= a - 1e-6 && frame(i.start) < b - 1e-6) {
            body += &drawn(i, frame(i.start) - a, frame(i.end) - a, b - a, (w, h, by), premiere, &found, &shapes, &mut silent, &mut cut);
        }
        body += "  </scene>\n";
    }
    let mut track = String::new();
    for s in &sounds {
        let What::File(src) = &s.what else { continue };
        let Some(f) = found.get(src) else { continue };
        if s.volume <= 0.0 {
            continue;
        }
        if s.speed != 1.0 {
            cut.lose("changed speed of a sound on its own");
        }
        let into = s.fades.0.max(s.melt);
        let fades = format!("{} fade-out=\"{}s\"", if into > 0.0 { format!(" fade-in=\"{}s\"", short(into)) } else { String::new() }, short(s.fades.1.max(s.tail)));
        track += &format!("  <audio src=\"{}\" start=\"{}s\" until=\"{}s\" skip=\"{}s\" volume=\"{}\"{fades}/>\n", safe(f), short(s.start), short(s.end), short(s.skip.max(0.0)), short(s.volume.min(4.0)));
    }
    if premiere && seen.iter().any(|i| i.pos != (0.0, 0.0)) {
        cut.notes.push("programs count the place of a moved clip in different ways in this format: compare the moved clips with the original".into());
    }
    let title = if cut.name.is_empty() { file.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string()) } else { cut.name.clone() };
    let text = format!("<film width=\"{w}\" height=\"{h}\" fps=\"{fps}\">\n  <style>\n    film {{ background: #000000; color: #ffffff }}\n    scene {{ padding: 0px }}\n    video, img, .colour, .missing {{ position: absolute; left: 0px; top: 0px; width: {w}px; height: {h}px; object-fit: contain; animation: none }}\n    h1 {{ position: absolute; left: 0px; width: {w}px; margin: 0px; text-align: center; font-weight: 600; font-size: {}px; line-height: 1.15; animation: none }}\n    @keyframes fade-away {{ to {{ opacity: 0 }} }}\n    .missing {{ background: #3a2030; display: flex; align-items: center; justify-content: center; text-align: center; font-size: {}px }}\n  </style>\n{track}{body}</film>\n", short((h * 0.075).round()), short((h * 0.045).round().max(24.0)));
    std::fs::write(&to, text).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    let count = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    let mut say = format!("{}  \"{title}\": {} long, {w}×{h}, {fps} frames a second. {} in {}, {} beside the picture\n", to.display(), stamp(total), count(seen.len(), "clip"), count(cuts.len() - 1, "scene"), count(sounds.len(), "sound"));
    if (rate - fps).abs() > 0.001 {
        say += &format!("It had {rate:.3} frames a second. A film here takes whole numbers: every cut is at the nearest frame, sound and picture stay together\n");
    }
    if files.copied > 0 {
        say += &format!("{} copied into {}, because a film only reads its own folder ({:.1} MB)\n", count(files.copied, "file"), home.join("footage").display(), files.bytes as f64 / 1e6);
    }
    for (m, n) in missing.iter().take(12) {
        say += &format!("missing: {m} ({}). Put it beside {} and run this again\n", count(*n, "clip"), file.display());
    }
    if missing.len() > 12 {
        say += &format!("missing: {} more files. Each clip without its file shows its name in the film: search for class=\"missing\"\n", missing.len() - 12);
    }
    if !cut.lost.is_empty() {
        say += "Not taken over, so look at these places:\n";
        cut.lost.iter().for_each(|(k, n)| say += &format!("  {n} × {k}\n"));
    }
    cut.marks.retain(|m| m.0 > -1e-6 && m.0 <= total);
    cut.marks.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !cut.marks.is_empty() {
        say += &format!("Markers: {}\n", cut.marks.iter().take(30).map(|(t, n)| format!("{} {n}", stamp(*t))).collect::<Vec<_>>().join("; "));
    }
    if silent > 0 {
        say += &format!("{} played backwards there. A film can't, so each stands still on its first picture\n", count(silent, "clip"));
    }
    cut.notes.iter().for_each(|n| say += &format!("note: {n}\n"));
    say += &format!("Next: postyframes check {} and postyframes sheet {}\n", to.display(), to.display());
    Ok(say)
}

#[allow(clippy::too_many_arguments)]
fn drawn(i: &Item, at: f64, until: f64, scene: f64, (w, h, by): (f64, f64, f64), premiere: bool, found: &HashMap<String, String>, shapes: &HashMap<String, Option<(f64, f64)>>, silent: &mut usize, cut: &mut Cut) -> String {
    let mut css = vec![];
    let mut moves = vec![];
    if i.melt > 0.0 || i.fades.0 > 0.0 {
        moves.push(format!("fade {}s linear both", short(i.melt.max(i.fades.0))));
    }
    let (fx, fy) = if premiere { (i.pos.0 * w, i.pos.1 * h) } else { (i.pos.0 * h / 100.0, -i.pos.1 * h / 100.0) };
    let shape = match &i.what {
        What::File(s) => found.get(s).and_then(|f| shapes.get(f)).copied().flatten(),
        _ => None,
    };
    let own = if i.fit == "none" && let Some(s) = shape { (s.0 * by / w).max(s.1 * by / h) } else { 1.0 };
    let mut tf = vec![];
    if fx.abs() > 0.05 || fy.abs() > 0.05 {
        tf.push(format!("translate({}px, {}px)", short(fx), short(fy)));
    }
    if i.turn != 0.0 {
        tf.push(format!("rotate({}deg)", short(i.turn)));
    }
    let (sx, sy) = (i.scale.0 * own, i.scale.1 * own);
    if (sx - 1.0).abs() > 1e-4 || (sy - 1.0).abs() > 1e-4 {
        tf.push(if (sx - sy).abs() < 1e-4 { format!("scale({})", short(sx)) } else { format!("scale({}, {})", short(sx), short(sy)) });
    }
    if i.fit == "cover" {
        css.push("object-fit: cover".to_string());
    }
    if i.seen < 0.999 {
        css.push(format!("opacity: {}", short(i.seen)));
    }
    if i.fades.1 > 0.0 {
        let d = i.fades.1.min(until - at);
        moves.push(format!("fade-away {}s {}s linear forwards", short(d), short(until - at - d)));
    }
    if !moves.is_empty() {
        css.push(format!("animation: {}", moves.join(", ")));
    }
    let place = |css: &[String], tf: &[String]| {
        let mut all = css.to_vec();
        if !tf.is_empty() {
            all.push(format!("transform: {}", tf.join(" ")));
        }
        if all.is_empty() { String::new() } else { format!(" style=\"{}\"", all.join("; ")) }
    };
    let when = format!("{}{}", if at > 1e-6 { format!(" at=\"{}s\"", short(at)) } else { String::new() }, if until < scene - 1e-6 { format!(" until=\"{}s\"", short(until)) } else { String::new() });
    let one = match &i.what {
        What::File(s) => match found.get(s) {
            None => format!("<div class=\"missing\"{when}>{}</div>", safe(if i.name.is_empty() { s } else { &i.name })),
            Some(f) if kinds(Path::new(f)) == "picture" => format!("<img src=\"{}\"{when}{}/>", safe(f), place(&css, &tf)),
            Some(f) => {
                let mut speed = i.speed;
                if speed < 0.0 {
                    *silent += 1;
                    speed = 0.0;
                }
                if speed > 8.0 {
                    cut.lose("speed above 8, played at 8");
                    speed = 8.0;
                }
                let pace = if (speed - 1.0).abs() > 1e-4 { format!(" speed=\"{}\"", short(speed)) } else { String::new() };
                let start = if at > 1e-6 { format!(" start=\"{}s\"", short(at)) } else { String::new() };
                format!("<video src=\"{}\"{when}{start} skip=\"{}s\"{pace} volume=\"{}\"{}></video>", safe(f), short(i.skip.max(0.0)), short(i.volume.clamp(0.0, 4.0)), place(&css, &tf))
            }
        },
        What::Colour(c) => {
            css.insert(0, format!("background: {c}"));
            format!("<div class=\"colour\"{when}{}></div>", place(&css, &tf))
        }
        What::Words(t, l) => {
            let size = l.size.map(|s| s * by).unwrap_or(h * 0.075);
            let lines = t.lines().count().max(1) as f64;
            let y = l.at.map_or(0.0, |p| -p.1 * by) + h / 2.0 - size * 1.15 * lines / 2.0;
            css.insert(0, format!("top: {}px", short(y.round())));
            if let Some(x) = l.at.map(|p| p.0 * by).filter(|x| x.abs() > 0.5) {
                css.push(format!("left: {}px", short(x.round())));
            }
            css.push(format!("font-size: {}px", short(size.round())));
            if let Some(c) = &l.colour {
                css.push(format!("color: {c}"));
            }
            if l.bold {
                css.push("font-weight: 800".into());
            }
            if let Some(a) = l.align.as_ref().filter(|a| *a == "left" || *a == "right") {
                css.push(format!("text-align: {a}"));
            }
            if let Some(f) = &l.font {
                cut.lose(format!("font \"{f}\", the words are in the film's own"));
            }
            format!("<h1{when}{}>{}</h1>", place(&css, &tf), safe(t).replace('\n', "<br/>"))
        }
    };
    format!("    {one}\n")
}
