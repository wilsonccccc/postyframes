use crate::parts::{attrs, tag_end};
use std::{collections::HashMap, path::Path, process::Command, sync::Mutex};
use vello_cpu::kurbo::{Point, Rect, Size, Vec2};

const GROUND: [&str; 7] = ["dim", "blur", "color", "place", "rays", "rows", "push"];
const EDGE: [&str; 4] = ["sticker", "halo", "neon", "doodle"];
const BEHIND: [&str; 8] = ["word", "number", "name", "card", "confetti", "lines", "echo", "clones"];
const WIDE: usize = 96;
const ASIDE: [f64; 6] = [-0.07, 0.07, -0.14, 0.14, -0.21, 0.21];
const SEEN: f64 = 14.0;

const PLAIN: [&str; 12] = ["src", "person", "look", "skip", "speed", "volume", "focus", "at", "until", "style", "id", "font"];
const ONLY: [(&str, &[&str]); 9] = [
    ("text", &["word", "name", "rows"]),
    ("value", &["number"]),
    ("label", &["word", "number", "name"]),
    ("ink", &["word", "number", "name"]),
    ("color", &["color", "rays", "rows", "echo", "confetti", "lines"]),
    ("colors", &["color", "rays", "rows", "echo", "confetti", "lines"]),
    ("ground", &["place"]),
    ("line", &["sticker", "halo", "neon", "doodle"]),
    ("inside", &["card"]),
];

type Notes = Vec<(String, String)>;
type Key = (std::path::PathBuf, u64, u64, u64);

static KNOWN: Mutex<Option<HashMap<Key, Outline>>> = Mutex::new(None);

#[derive(Clone)]
struct Masks {
    w: usize,
    h: usize,
    sums: Vec<Vec<f64>>,
}

impl Masks {
    fn new(w: usize, h: usize, frames: &[&[u8]]) -> Masks {
        let sums = frames.iter().map(|f| {
            let mut s = vec![0.0; (w + 1) * (h + 1)];
            for y in 0..h {
                let mut row = 0.0;
                for x in 0..w {
                    row += f[y * w + x] as f64 / 255.0;
                    s[(y + 1) * (w + 1) + x + 1] = s[y * (w + 1) + x + 1] + row;
                }
            }
            s
        }).collect();
        Masks { w, h, sums }
    }

    fn sum(&self, f: usize, x: f64, y: f64) -> f64 {
        let (x, y) = (x.clamp(0.0, self.w as f64), y.clamp(0.0, self.h as f64));
        let (i, j) = ((x as usize).min(self.w - 1), (y as usize).min(self.h - 1));
        let (u, v) = (x - i as f64, y - j as f64);
        let s = |a: usize, b: usize| self.sums[f][b * (self.w + 1) + a];
        (s(i, j) * (1.0 - u) + s(i + 1, j) * u) * (1.0 - v) + (s(i, j + 1) * (1.0 - u) + s(i + 1, j + 1) * u) * v
    }

    fn total(&self, f: usize, r: Rect) -> f64 {
        self.sum(f, r.x1, r.y1) - self.sum(f, r.x0, r.y1) - self.sum(f, r.x1, r.y0) + self.sum(f, r.x0, r.y0)
    }
}

fn read(file: &Path, skip: f64, long: f64) -> Result<Masks, String> {
    let mut made = Err("the outline of the person did not come along with the page".to_string());
    let v = crate::carried::ask("outline", file, &format!("{skip:.3}|{long:.3}"), || {
        let (value, masks) = match outline(file, skip, long) {
            Ok((w, h, all)) => (serde_json::json!({"size": [w, h], "all": crate::bare::base64(&all)}), Ok(Masks::new(w, h, &all.chunks_exact(w * h).collect::<Vec<_>>()))),
            Err(m) => (serde_json::json!({"no": m}), Err(m)),
        };
        made = masks;
        value
    });
    if !crate::carried::away() {
        return made;
    }
    if let Some(m) = v["no"].as_str() {
        return Err(m.to_string());
    }
    let (w, h) = (v["size"][0].as_u64().unwrap_or(0) as usize, v["size"][1].as_u64().unwrap_or(0) as usize);
    match v["all"].as_str().and_then(crate::lottie::base64) {
        Some(all) if w * h > 0 => Ok(Masks::new(w, h, &all.chunks_exact(w * h).collect::<Vec<_>>())),
        _ => made,
    }
}

type Outline = (usize, usize, Vec<u8>);

fn outline(file: &Path, skip: f64, long: f64) -> Result<Outline, String> {
    let meta = std::fs::metadata(file).map_err(|e| e.to_string())?;
    let when = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
    let key = (file.to_path_buf(), when ^ meta.len(), (skip * 1000.0) as u64, (long * 1000.0) as u64);
    if let Some(m) = KNOWN.lock().ok().and_then(|k| k.as_ref()?.get(&key).cloned()) {
        return Ok(m);
    }
    let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
    let (cw, ch) = crate::clip::shape(file).ok_or(format!("the video \"{name}\" can't be read"))?;
    let (w, h) = (WIDE, ((WIDE as f64 * ch / cw).round() as usize).max(2));
    let file = &file.canonicalize().map_err(|_| format!("\"{name}\" was not found"))?;
    let decoder = crate::clip::plain(file, &std::env::temp_dir())?.decoder;
    let mut c = Command::new("ffmpeg");
    c.args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-format_whitelist", crate::sound::MEDIA]).args(decoder.iter().flat_map(|d| ["-c:v", d.as_str()]));
    c.args(["-ss", &format!("{skip:.3}"), "-t", &format!("{long:.3}"), "-i"]).arg(file);
    c.args(["-an", "-vf", &format!("fps={:.4},format=yuva420p,alphaextract,scale={w}:{h}:flags=area,format=gray", (SEEN / long).min(12.0)), "-f", "rawvideo", "-"]);
    let o = c.output().map_err(|_| "ffmpeg was not found")?;
    let frames: Vec<&[u8]> = o.stdout.chunks_exact(w * h).collect();
    if frames.is_empty() {
        return Err(format!("\"{name}\" has no picture at {skip:.1} s"));
    }
    if frames.iter().all(|f| f.iter().all(|v| *v > 250)) {
        return Err(format!("\"{name}\" has no clear background, so nothing can stand behind the person. Make it with `postyframes cutout clip.mp4 -o person.webm`"));
    }
    if frames.iter().all(|f| f.iter().map(|v| *v as usize).sum::<usize>() < w * h) {
        return Err(format!("nobody is in \"{name}\" at that time"));
    }
    let made = (w, h, frames.concat());
    if let Ok(mut k) = KNOWN.lock() {
        k.get_or_insert_default().insert(key, made.clone());
    }
    Ok(made)
}

fn watched(file: &Path, from: f64, to: f64) -> Vec<crate::face::Face> {
    faces(crate::carried::ask("faces", file, &format!("{from:.3}|{to:.3}"), || crate::face::each(file, from, to).iter().map(|f| [f.at, f.x, f.y, f.w, f.h, f.sure]).collect()))
}

pub fn first(file: &Path, from: f64, to: f64) -> Option<crate::face::Face> {
    faces(crate::carried::ask("face", file, &format!("{from:.3}|{to:.3}"), || crate::face::main(file, from, to).iter().map(|f| [f.at, f.x, f.y, f.w, f.h, f.sure]).collect())).pop()
}

fn faces(v: serde_json::Value) -> Vec<crate::face::Face> {
    v.as_array().into_iter().flatten().map(|f| [0, 1, 2, 3, 4, 5].map(|i| f[i].as_f64().unwrap_or(0.0))).map(|[at, x, y, w, h, sure]| crate::face::Face { at, x, y, w, h, sure }).collect()
}

struct Seen {
    masks: Masks,
    size: Size,
    scale: f64,
    left: f64,
    top: f64,
    spare: f64,
    focus: (f64, f64),
    faces: Vec<Rect>,
    grown: (f64, f64),
}

impl Seen {
    fn new(masks: Masks, clip: (f64, f64), size: Size, focus: Option<(f64, f64)>, faces: &[Rect]) -> Result<Seen, String> {
        let k = (size.width / clip.0).max(size.height / clip.1);
        let spare = (clip.0 * k - size.width, clip.1 * k - size.height);
        let wide = |f: &Rect| Rect::new((f.x0 - f.width() * 0.3) * clip.0 * k, f.y0 * clip.1 * k, (f.x1 + f.width() * 0.3) * clip.0 * k, f.y1 * clip.1 * k);
        let all = faces.iter().map(wide).reduce(|a, b| a.union(b));
        let middle = match all {
            Some(r) => Point::new(r.center().x / (clip.0 * k), (r.center().y + size.height * 0.08) / (clip.1 * k)),
            None => masks.middle(),
        };
        let auto = |want: f64, spare: f64| if spare < 1.0 { 0.5 } else { (want / spare).clamp(0.0, 1.0) };
        if focus.is_none() && faces.len() > 1 && let Some(r) = all && r.width().min(clip.0 * k) > size.width + 1.0 {
            let who = |i: usize| match (i, faces.len()) {
                (0, _) => "on the left".to_string(),
                (i, n) if i + 1 == n => "on the right".to_string(),
                (1, 3) => "in the middle".to_string(),
                (i, _) => format!("number {} from the left", i + 1),
            };
            let one: Vec<String> = faces.iter().enumerate().map(|(i, f)| format!("focus=\"{:.0}% 50%\" for the one {}", auto(f.center().x * clip.0 * k - size.width / 2.0, spare.0) * 100.0, who(i))).collect();
            return Err(format!("{} people are in the clip, and {:.0} x {:.0} has no room for all of them. Say who stays: {}", faces.len(), size.width, size.height, one.join(", ")));
        }
        let focus = focus.unwrap_or_else(|| (auto(middle.x * clip.0 * k - size.width / 2.0, spare.0), auto(middle.y * clip.1 * k - size.height / 2.0, spare.1)));
        let (left, top) = (spare.0 * focus.0, spare.1 * focus.1);
        let faces = faces.iter().map(|f| Rect::new(f.x0 * clip.0 * k - left, f.y0 * clip.1 * k - top, f.x1 * clip.0 * k - left, f.y1 * clip.1 * k - top)).collect();
        Ok(Seen { scale: masks.w as f64 / (clip.0 * k), left, top, spare: spare.0, masks, size, focus, faces, grown: (1.0, 0.0) })
    }

    fn moved(&self, by: f64) -> Option<Seen> {
        let left = self.left + by * self.size.width;
        let faces: Vec<Rect> = self.faces.iter().map(|f| *f + Vec2::new(self.left - left, 0.0)).collect();
        let whole = faces.iter().all(|f| f.x0 - f.width() * 0.3 >= 0.0 && f.x1 + f.width() * 0.3 <= self.size.width);
        ((0.0..=self.spare).contains(&left) && self.spare >= 1.0 && whole).then(|| Seen { masks: self.masks.clone(), left, focus: (left / self.spare, self.focus.1), faces, ..*self })
    }

    fn face(&self) -> Option<Rect> {
        let own = Rect::from_origin_size((0.0, 0.0), self.size);
        self.faces.iter().copied().filter(|f| f.intersect(own).area() > f.area() * 0.6).max_by(|a, b| a.area().total_cmp(&b.area()))
    }

    fn cut(&self) -> Option<Rect> {
        let own = Rect::from_origin_size((0.0, 0.0), self.size);
        let whole = |f: &Rect| f.intersect(own).area() > f.area() * 0.95;
        if self.faces.iter().any(whole) { None } else { self.faces.iter().copied().max_by(|a, b| a.intersect(own).area().max(0.0).total_cmp(&b.intersect(own).area().max(0.0))) }
    }

    fn there(&self, r: Rect) -> Rect {
        Rect::new((r.x0 + self.left) * self.scale, (r.y0 + self.top) * self.scale, (r.x1 + self.left) * self.scale, (r.y1 + self.top) * self.scale)
    }

    fn cover(&self, f: usize, r: Rect) -> f64 {
        let foot = Point::new(self.face().map_or(self.size.width / 2.0, |f| f.center().x), self.size.height);
        let back = |p: Point| foot + (p - foot) / self.grown.0;
        let m = self.there(Rect::from_points(back(r.origin()), back(Point::new(r.x1, r.y1))).inset(self.grown.1));
        if m.area() <= 0.0 { 0.0 } else { (self.masks.total(f, m) / m.area()).clamp(0.0, 1.0) }
    }

    fn worst(&self, r: Rect) -> f64 {
        (0..self.masks.sums.len()).map(|f| self.cover(f, r)).fold(0.0, f64::max)
    }

    fn usual(&self, r: Rect) -> f64 {
        (0..self.masks.sums.len()).map(|f| self.cover(f, r)).sum::<f64>() / self.masks.sums.len() as f64
    }

    fn body(&self) -> Rect {
        let (n, m) = (48.0, self.size);
        let part = |i: f64, tall: bool| if tall { Rect::new(0.0, m.height * i / n, m.width, m.height * (i + 1.0) / n) } else { Rect::new(m.width * i / n, 0.0, m.width * (i + 1.0) / n, m.height) };
        let span = |tall: bool| {
            let lit: Vec<f64> = (0..48).map(f64::from).filter(|i| self.usual(part(*i, tall)) > 0.05).collect();
            (lit.first().copied().unwrap_or(0.0) / n, lit.last().map_or(1.0, |v| (v + 1.0) / n))
        };
        let (x, y) = (span(false), span(true));
        Rect::new(x.0 * m.width, y.0 * m.height, x.1 * m.width, y.1 * m.height)
    }

    fn head(&self) -> Point {
        if let Some(f) = self.face() {
            return f.center();
        }
        let b = self.body();
        let high = Rect::new(b.x0, b.y0, b.x1, b.y0 + (b.height() * 0.45).min(b.width() * 1.1));
        let n = 24;
        let parts: Vec<(f64, f64)> = (0..n).map(|i| {
            let x = high.x0 + high.width() * i as f64 / n as f64;
            let w = high.width() / n as f64;
            (x + w / 2.0, self.usual(Rect::new(x, high.y0, x + w, high.y1)))
        }).collect();
        let all: f64 = parts.iter().map(|p| p.1).sum();
        Point::new(if all > 0.0 { parts.iter().map(|p| p.0 * p.1).sum::<f64>() / all } else { high.center().x }, high.center().y)
    }
}

impl Masks {
    fn holds(&self, f: Rect) -> bool {
        let r = Rect::new(f.x0 * self.w as f64, f.y0 * self.h as f64, f.x1 * self.w as f64, f.y1 * self.h as f64);
        (0..self.sums.len()).map(|k| self.total(k, r)).sum::<f64>() > 0.5 * r.area() * self.sums.len() as f64
    }

    fn middle(&self) -> Point {
        let (w, h) = (self.w as f64, self.h as f64);
        let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
        for f in 0..self.sums.len() {
            for i in 0..self.w {
                let v = self.total(f, Rect::new(i as f64, 0.0, i as f64 + 1.0, h));
                (x, n) = (x + v * (i as f64 + 0.5), n + v);
            }
            for j in 0..self.h {
                y += self.total(f, Rect::new(0.0, j as f64, w, j as f64 + 1.0)) * (j as f64 + 0.5);
            }
        }
        Point::new(x / n.max(1e-9) / w, y / n.max(1e-9) / h)
    }
}

struct Line {
    text: String,
    ends: Vec<f64>,
    ink: Rect,
    wide: f64,
}

struct Put {
    score: f64,
    size: f64,
    at: Vec<Point>,
    box_: Rect,
}

fn broken(text: &str) -> Vec<Vec<String>> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let n = words.len();
    let join = |a: usize, b: usize| words[a..b].join(" ");
    let mut out = vec![vec![join(0, n)]];
    (1..n).for_each(|i| out.push(vec![join(0, i), join(i, n)]));
    if n >= 3 && n <= 6 {
        (1..n - 1).for_each(|i| (i + 1..n).for_each(|j| out.push(vec![join(0, i), join(i, j), join(j, n)])));
    }
    out
}

fn ends_of_words(text: &str) -> Vec<bool> {
    let all: Vec<char> = text.chars().collect();
    let gap = |i: Option<usize>| i.and_then(|i| all.get(i)).is_none_or(|c| *c == ' ');
    (0..all.len()).map(|i| all[i] != ' ' && (gap(i.checked_sub(1)) || gap(Some(i + 1)))).collect()
}

fn exact(text: &str) -> Vec<bool> {
    text.split(' ').flat_map(|w| {
        let number = w.chars().any(|c| c.is_ascii_digit());
        w.chars().map(move |_| number).chain([false])
    }).take(text.chars().count()).collect()
}

fn settled(seen: &Seen, ways: &[Vec<Line>], named: bool) -> Option<(usize, Put)> {
    let Size { width: w, height: h } = seen.size;
    let head = seen.head();
    let (high, low) = if h > w { (h * 0.11, h * 0.72) } else { (h * 0.06, h * 0.93) };
    let low = if named { low - w.min(h) * 0.13 } else { low };
    for (most, letter, upper, least) in [(0.3, 0.55, 0.3, 0.05), (0.36, 0.72, 0.42, 0.03), (0.36, 0.72, 0.42, -1.0)] {
        let mut best: Option<(f64, usize, Put)> = None;
        for (k, lines) in ways.iter().enumerate() {
            let strict: Vec<(Vec<bool>, Vec<bool>)> = lines.iter().map(|l| (exact(&l.text), ends_of_words(&l.text))).collect();
            let wide = lines.iter().map(|l| l.wide).fold(0.0, f64::max);
            let tall = lines.len() as f64 * 0.92;
            let top = (w * 0.9 / wide).min((low - high) / tall * 1.15);
            for step in 0..14 {
                let size = top * 0.93f64.powi(step);
                if size * 0.72 < w.min(h) * 0.07 {
                    break;
                }
                let room = w * 0.95 - wide * size;
                let xs = if room < w * 0.12 { 1 } else { 17 };
                for i in 0..xs {
                    let x = if xs == 1 { (w - wide * size) / 2.0 } else { w * 0.05 + (room - w * 0.05) * i as f64 / 16.0 };
                    for j in 0..=28 {
                        let ink = lines[0].ink.y0 * size;
                        let span = (low - high) - (tall - 0.2) * size;
                        if span < 0.0 {
                            continue;
                        }
                        let y = high + span * j as f64 / 28.0 - ink;
                        let at: Vec<Point> = lines.iter().enumerate().map(|(n, l)| Point::new(x + (wide - l.wide) * size / 2.0, y + n as f64 * size * 0.92)).collect();
                        let inks: Vec<Rect> = lines.iter().zip(&at).map(|(l, p)| Rect::new(p.x + l.ink.x0 * size, p.y + l.ink.y0 * size, p.x + l.ink.x1 * size, p.y + l.ink.y1 * size)).collect();
                        let hidden = inks.iter().map(|r| seen.worst(*r) * r.area()).sum::<f64>() / inks.iter().map(Rect::area).sum::<f64>();
                        if hidden > most || hidden < least {
                            continue;
                        }
                        let bad = lines.iter().zip(&inks).zip(&at).zip(&strict).any(|(((l, r), p), (exact, ends))| {
                            let n = l.text.chars().count().max(1);
                            let part = |c: usize| seen.worst(Rect::new(p.x + if c == 0 { 0.0 } else { l.ends[c - 1] * size }, r.y0, p.x + l.ends[c] * size, r.y1));
                            let short = if n < 4 { 0.16 } else { most };
                            seen.worst(*r) > short || seen.worst(Rect::new(r.x0, r.y0, r.x1, r.center().y)) > upper || (0..n.min(l.ends.len())).any(|c| part(c) > if exact[c] { 0.06 } else if ends[c] { 0.2 } else { letter })
                        });
                        if bad {
                            continue;
                        }
                        let all = inks.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
                        if all.y1 > low + h * 0.01 || all.x1 > w * 0.96 || all.x0 < w * 0.04 {
                            continue;
                        }
                        let share = all.width() * size / (w * h);
                        let score = share.sqrt() * (1.0 - 0.9 * (hidden - 0.17).abs()) * (1.0 - 0.2 * (all.center().x - head.x).abs() / w);
                        if best.as_ref().is_none_or(|b| score > b.0) {
                            best = Some((score, k, Put { score, size, at, box_: all }));
                        }
                    }
                }
            }
        }
        if let Some((_, k, put)) = best {
            return Some((k, put));
        }
    }
    None
}

fn boxed(seen: &Seen, wide: f64, tall: f64) -> Option<Rect> {
    let Size { width: w, height: h } = seen.size;
    let (high, low) = if h > w { (h * 0.12, h * 0.7) } else { (h * 0.06, h * 0.94) };
    let mut best: Option<(f64, Rect)> = None;
    for step in 0..9 {
        let (bw, bh) = (wide * 0.92f64.powi(step), tall * 0.92f64.powi(step));
        for i in 0..=16 {
            for j in 0..=12 {
                let x = w * 0.045 + (w * 0.91 - bw) * i as f64 / 16.0;
                let y = high + (low - high - bh) * j as f64 / 12.0;
                let r = Rect::new(x, y, x + bw, y + bh);
                let hidden = seen.worst(r);
                if hidden > 0.24 || low - high < bh || seen.worst(r.inset(-0.2 * bw.min(bh))) > 0.2 {
                    continue;
                }
                let score = bw * (1.0 - 1.2 * (hidden - 0.1).abs());
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, r));
                }
            }
        }
    }
    best.map(|b| b.1)
}

struct Tag<'a> {
    a: HashMap<&'a str, &'a str>,
    inner: &'a str,
    n: usize,
    dir: &'a Path,
    film: Size,
    font: String,
}

impl Tag<'_> {
    fn get(&self, k: &str) -> Option<&str> {
        self.a.get(k).copied().filter(|v| !v.trim().is_empty())
    }

    fn secs(&self, k: &str) -> Result<Option<f64>, String> {
        self.get(k).map(|v| crate::style::seconds(v).map_err(|_| format!("{k}=\"{v}\" is not a time. Write {k}=\"1.5s\""))).transpose()
    }

    fn inks(&self, usual: &[&str]) -> Result<Vec<String>, String> {
        let mut own: Vec<String> = self.get("colors").or(self.get("color")).map_or(vec![], |v| crate::css::split_top(v, ',').iter().map(|c| c.trim().to_string()).collect());
        for c in &own {
            crate::style::color(c).map_err(|_| format!("\"{c}\" is not a colour. Write #ff5a36"))?;
        }
        let have = own.len();
        own.extend(usual.iter().skip(have).map(|c| c.to_string()));
        Ok(own)
    }

    fn time(&self) -> String {
        format!(" at=\"{}\"", self.get("at").unwrap_or("0s"))
    }

    fn make(&self, told: &mut Vec<String>) -> Result<String, String> {
        let known = || format!("Ground: {}. Edge: {}. Behind the person: {}. And freeze. One of each group goes together: look=\"color sticker word\"", GROUND.join(", "), EDGE.join(", "), BEHIND.join(", "));
        let looks: Vec<&str> = self.get("look").ok_or_else(|| format!("needs look. {}", known()))?.split_whitespace().collect();
        if let Some(x) = looks.iter().find(|l| !GROUND.contains(l) && !EDGE.contains(l) && !BEHIND.contains(l) && **l != "freeze") {
            return Err(format!("look=\"{x}\" is not known. {}", known()));
        }
        for k in self.a.keys().filter(|k| !PLAIN.contains(k)) {
            let Some((_, need)) = ONLY.iter().find(|o| o.0 == *k) else {
                return Err(format!("{k}= does nothing here. There are {}, {}", PLAIN[..11].join(", "), ONLY[..8].iter().map(|o| o.0).collect::<Vec<_>>().join(", ")));
            };
            if !need.iter().any(|l| looks.contains(l)) {
                return Err(format!("{k}= does nothing with look=\"{}\". It belongs to {}", looks.join(" "), need.join(", ")));
            }
        }
        if !self.inner.trim().is_empty() && !looks.contains(&"card") {
            return Err(format!("what stands inside is only shown with look=\"card\", not with look=\"{}\". Take it out, or put it after </around>", looks.join(" ")));
        }
        let one = |group: &[&'static str]| -> Result<Option<&'static str>, String> {
            let mine: Vec<&'static str> = group.iter().copied().filter(|g| looks.contains(g)).collect();
            if mine.len() > 1 { Err(format!("look has {} together, and only one of them can be seen. {}", mine.join(" and "), known())) } else { Ok(mine.first().copied()) }
        };
        let (mut ground, edge, behind) = (one(&GROUND)?, one(&EDGE)?, one(&BEHIND)?);
        let (src, person) = (self.get("src").ok_or("needs src=\"clip.mp4\", the whole clip")?, self.get("person").ok_or("needs person=\"person.webm\", the person of the same clip: `postyframes cutout clip.mp4 -o person.webm`")?);
        let (whole, cut) = (crate::film::inside(self.dir, src)?, crate::film::inside(self.dir, person)?);
        let clip = crate::clip::shape(&cut).ok_or(format!("the video \"{person}\" can't be read"))?;
        let full = crate::clip::shape(&whole).ok_or(format!("the video \"{src}\" can't be read"))?;
        if (clip.0 / clip.1 / (full.0 / full.1) - 1.0).abs() > 0.02 {
            return Err(format!("\"{src}\" is {:.0} x {:.0} and \"{person}\" {:.0} x {:.0}, so the person would not lie on themselves. Cut the person out of this clip: `postyframes cutout {src} -o {person}`", full.0, full.1, clip.0, clip.1));
        }
        let own = self.get("style").unwrap_or("").replace('"', "'");
        let side = |k: &str, or: f64| own.split(';').filter_map(|d| d.split_once(':')).find(|d| d.0.trim() == k).and_then(|d| d.1.trim().strip_suffix("px")?.parse::<f64>().ok()).unwrap_or(or);
        let size = Size::new(side("width", self.film.width), side("height", self.film.height));
        let speed = self.get("speed").map_or(Ok(1.0), |v| v.parse::<f64>().map_err(|_| format!("speed=\"{v}\": one number here, the same speed for the whole clip")))?;
        let (skip, long) = (self.secs("skip")?.unwrap_or(0.0), crate::sound::seconds(&cut).unwrap_or(4.0));
        let still = looks.contains(&"freeze");
        let at = match self.get("at") {
            None => 0.0,
            Some(v) => match crate::style::seconds(v) {
                Ok(t) => t,
                Err(_) if still => return Err(format!("at=\"{v}\": freeze needs a time in seconds, at=\"1.5s\"")),
                Err(_) => 0.0,
            },
        };
        let begin = (skip + at * speed).min((long - 0.1).max(0.0));
        let stop = self.get("until").and_then(|v| crate::style::seconds(v).ok()).map_or(long, |u| (skip + u * speed).min(long));
        let masks = read(&cut, begin, if still { 0.12 } else { (stop - begin).clamp(0.12, 90.0) })?;
        let focus = self.get("focus").map(|v| {
            let mut it = v.split_whitespace().map(|p| p.strip_suffix('%').and_then(|p| p.parse::<f64>().ok()).map(|p| (p / 100.0).clamp(0.0, 1.0)));
            match (it.next().flatten(), it.next()) {
                (Some(x), None) => Ok((x, 0.5)),
                (Some(x), Some(Some(y))) => Ok((x, y)),
                _ => Err(format!("focus=\"{v}\": which part of the clip stays when it is cut, across and down: focus=\"40% 50%\"")),
            }
        }).transpose()?;
        let watch = if still { begin + 0.8 } else { stop.min(begin + 30.0) }.min(long).max(begin + 0.3);
        let faces: Vec<Rect> = watched(&whole, begin, watch).iter().map(|f| Rect::new(f.x, f.y, f.x + f.w, f.y + f.h)).filter(|f| masks.holds(*f)).collect();
        let seen = Seen::new(masks, clip, size, focus, &faces)?;
        let u = size.width.min(size.height);
        let grown = (if edge == Some("sticker") { 1.04 } else if ground == Some("push") { 1.14 } else { 1.0 }, u * match edge { Some("sticker" | "neon") => 0.013, Some("doodle") => 0.02, _ => 0.0 });
        let seen = Seen { grown, ..seen };
        let seen = if focus.is_none() { self.roomy(seen, behind) } else { seen };
        if let Some(f) = seen.cut() {
            told.push(format!("<around look=\"{}\">: the edge of the picture cuts the face, which stands at left {:.0} to {:.0} px, top {:.0} to {:.0} px of {:.0} x {:.0}. {}", looks.join(" "), f.x0, f.x1, f.y0, f.y1, size.width, size.height, if focus.is_some() { "Take focus out, then the face is found by itself, or change it" } else { "Take a clip in which the person stands further away, or a wider film" }));
        }
        let (body, head) = (seen.body(), seen.head());
        let n = self.n;
        let time = self.time();
        let lay = "position: absolute; inset: 0px; width: 100%; height: 100%";
        let spot = format!("object-fit: cover; object-position: {:.1}% {:.1}%", seen.focus.0 * 100.0, seen.focus.1 * 100.0);
        let pace = if still { format!("skip=\"{begin:.3}s\" start=\"{at}s\" speed=\"0 0s, 0 1s\"") } else { format!("skip=\"{skip}s\" start=\"0s\" speed=\"{speed}\"") };
        let video = |file: &str, more: &str, css: &str| format!("<video src=\"{file}\" {pace}{} muted {more} style=\"{lay}; {spot}; {css}\"/>", if css.contains("animation") { time.as_str() } else { "" });
        let late = self.get("at").is_some_and(|v| crate::style::seconds(v).is_ok_and(|t| t > 0.0) || crate::style::seconds(v).is_err());
        let fade = if late { "animation: fade 0.35s ease-out both" } else { "" };
        let from = if late { time.as_str() } else { "" };
        let base = format!("<video src=\"{src}\" skip=\"{skip}s\" speed=\"{speed}\" {} style=\"{lay}; {spot}\"/>", self.get("volume").map_or("muted".into(), |v| format!("volume=\"{v}\"")));
        if ground.is_none() && (matches!(behind, Some("word" | "number" | "name")) || matches!(edge, Some("halo" | "neon")) || still) {
            ground = Some("half");
        }
        let worded = |k: &str| self.get(k).ok_or(format!("look=\"{}\" needs {k}", behind.unwrap_or("")));
        let mut css = String::new();
        let mut back = String::new();
        let mut keep = "";
        let under = match ground {
            Some("color") => self.inks(&["#ff5a36", "#ffb03a"])?,
            Some("rays") => self.inks(&["#ffc531", "#ff9d1f"])?,
            _ => vec![],
        };
        match ground {
            Some("half") => back += &video(src, "", &format!("filter: brightness({}); {fade}", if edge == Some("neon") { 0.35 } else { 0.62 })),
            Some("dim") => back += &video(src, "", &format!("filter: saturate(0) brightness(0.45); {fade}")),
            Some("blur") => back += &video(src, "", &format!("filter: blur({:.1}px); transform: scale(1.06); {fade}", u * 0.02)),
            Some("push") => {
                css += &format!("@keyframes pf-push{n} {{ from {{ transform: scale(1); filter: blur(0px) brightness(1) }} to {{ transform: scale(1.03); filter: blur({:.1}px) brightness(0.8) }} }} @keyframes pf-hold{n} {{ from {{ transform: scale(1) }} to {{ transform: scale(1.14) }} }} ", u * 0.014);
                back += &video(src, "", &format!("transform-origin: {:.1}px {:.1}px; animation: pf-push{n} 1.6s ease-out both", head.x, head.y));
                keep = "push";
            }
            Some("color") => {
                let c = self.inks(&["#ff5a36", "#ffb03a"])?;
                back += &format!("<div decorative{from} style=\"{lay}; background: linear-gradient(125deg, {}, {}); {fade}\"></div>", c[0], c[1]);
            }
            Some("rays") => {
                let c = self.inks(&["#ffc531", "#ff9d1f"])?;
                let r = size.width.hypot(size.height) * 1.02;
                css += &format!("@keyframes pf-ray{n} {{ from {{ transform: rotate(0deg) }} to {{ transform: rotate(360deg) }} }} ");
                back += &format!("<div decorative{from} style=\"{lay}; overflow: hidden; {fade}\"><div style=\"position: absolute; left: {:.0}px; top: {:.0}px; width: {:.0}px; height: {:.0}px; background: repeating-conic-gradient({} 0deg 12deg, {} 12deg 24deg); animation: pf-ray{n} 60s linear infinite\"></div></div>", head.x - r, head.y - r, 2.0 * r, 2.0 * r, c[0], c[1]);
            }
            Some("rows") => back += &self.rows(&mut css, size, from, fade)?,
            Some("place") => {
                let file = self.get("ground").ok_or("look=\"place\" needs ground=\"street.jpg\", the picture or clip behind the person")?;
                crate::film::inside(self.dir, file)?;
                css += &format!("@keyframes pf-drift{n} {{ from {{ transform: scale(1.03) }} to {{ transform: scale(1.09) }} }} ");
                let moves = file.rsplit('.').next().is_some_and(|e| ["mp4", "mov", "webm", "mkv", "m4v"].contains(&e.to_ascii_lowercase().as_str()));
                let look = format!("{lay}; object-fit: cover; filter: blur({:.1}px); animation: pf-drift{n} 9s ease-out both", u * 0.004);
                back += &if moves { format!("<video src=\"{file}\"{time} muted loop style=\"{look}\"/>") } else { format!("<img src=\"{file}\" alt=\"\"{time} style=\"{look}\"/>") };
            }
            _ => {}
        }
        let mut front = String::new();
        match behind {
            Some(b @ ("word" | "number" | "name")) => {
                let words = if b == "number" { worded("value")? } else { worded("text")? };
                let (put, lines) = self.set(&seen, words)?;
                let ink = self.get("ink").map_or_else(|| inked(&under), |v| crate::style::color(v).map(|_| v.to_string()).map_err(|_| format!("ink=\"{v}\" is not a colour. Write ink=\"#ffffff\"")))?;
                css += &format!("@keyframes pf-up{n} {{ from {{ transform: translateY(45%); opacity: 0 }} 35% {{ opacity: 1 }} to {{ transform: translateY(0%); opacity: 1 }} }} ");
                for (i, (line, p)) in lines.iter().zip(&put.at).enumerate() {
                    let count = if b == "number" && counts(&line.text) { " count-from=\"0\" count-duration=\"1.1s\"" } else { "" };
                    back += &format!("<h1{time}{count} style=\"position: absolute; left: {:.1}px; top: {:.1}px; width: {:.1}px; text-align: center; white-space: nowrap; font-size: {:.1}px; font-weight: 900; line-height: 1; letter-spacing: 0px; {}color: {ink}; animation: pf-up{n} 0.55s cubic-bezier(0.2, 0.9, 0.25, 1) {:.2}s both\">{}</h1>", p.x, p.y, line.wide * put.size + 2.0, put.size, self.get("font").map_or(String::new(), |f| format!("font-family: '{}'; ", f.replace(['\'', '"', ';'], ""))), i as f64 * 0.08, line.text);
                }
                if let Some(l) = self.get("label") {
                    front += &self.label(&seen, l, put.box_, &time);
                }
            }
            Some("card") => {
                if self.inner.trim().is_empty() {
                    return Err("look=\"card\" shows what you write inside: <around look=\"card\" …><img src=\"shoe.jpg\"/></around>".into());
                }
                let wide = size.width * if size.height > size.width { 0.62 } else { 0.42 };
                let r = boxed(&seen, wide, wide * 0.72).ok_or("the person fills the picture, so no card fits beside them. Take a wider clip, or look=\"word\"")?;
                let tilt = if r.center().x < head.x { -3.0 } else { 3.0 };
                css += &format!("@keyframes pf-card{n} {{ from {{ transform: translateY(30%) rotate({:.0}deg); opacity: 0 }} 40% {{ opacity: 1 }} to {{ transform: translateY(0%) rotate({tilt:.0}deg); opacity: 1 }} }} ", tilt * 3.0);
                back += &format!("<div{time} style=\"position: absolute; left: {:.1}px; top: {:.1}px; width: {:.1}px; height: {:.1}px; box-sizing: border-box; overflow: hidden; display: flex; flex-direction: column; align-items: center; justify-content: center; background: var(--card, #ffffff); color: var(--card-ink, #14151f); border-radius: {:.0}px; box-shadow: 0px {:.0}px {:.0}px #00000059; animation: pf-card{n} 0.6s cubic-bezier(0.2, 0.9, 0.25, 1) both\">{}</div>", r.x0, r.y0, r.width(), r.height(), u * 0.03, u * 0.014, u * 0.045, self.inner);
            }
            Some("confetti") => {
                let c = format!(" colors=\"{}\"", self.inks(&["#ffd23f", "#ff4f79", "#3ddcff", "#ffffff"])?.join(", "));
                let from = |n: usize, hole: usize, s: f64| format!("<burst{time} n=\"{n}\" hole=\"{hole}\"{c} style=\"position: absolute; left: {:.0}px; top: {:.0}px; width: {s:.0}px; height: {s:.0}px\"/>", head.x - s / 2.0, head.y - s / 2.0);
                back += &from(90, 20, size.width.max(size.height) * 1.1);
                front += &from(14, 46, size.width.max(size.height) * 1.25);
            }
            Some("lines") => back += &self.speed_lines(size, head, body)?,
            Some(b @ ("echo" | "clones")) => {
                let free = if head.x > size.width / 2.0 { -1.0 } else { 1.0 };
                let echo = b == "echo";
                let c = self.inks(&["#ffb84d", "#ff7a5c", "#ff4fa0"])?;
                let all: Vec<(f64, f64, f64, f64)> = if echo { (1..=3).rev().map(|i| (free * u * 0.15 * i as f64, 1.0, 1.0 - 0.18 * i as f64, 0.1 * i as f64)).collect() } else { [(-1.0, 0.14), (1.0, 0.28)].iter().map(|(s, l)| (s * (size.width * 0.3).max(body.width() * 0.52), if body.y0 < size.height * 0.02 { 1.0 } else { 0.84 }, 1.0, *l)).collect() };
                for (i, (dx, k, o, late)) in all.iter().enumerate() {
                    let look = if echo { format!("duotone(#1b1464 {})", c[(all.len() - 1 - i).min(c.len() - 1)]) } else { "brightness(0.72)".into() };
                    css += &format!("@keyframes pf-out{n}-{i} {{ from {{ transform: translateX(0px) scale(1); opacity: 0 }} to {{ transform: translateX({dx:.0}px) scale({k}); opacity: {o:.2} }} }} ");
                    let play = if still { pace.clone() } else { format!("skip=\"{skip}s\" speed=\"{speed}\" start=\"{late:.2}s\"") };
                    back += &format!("<video src=\"{person}\" {play}{time} muted style=\"{lay}; {spot}; transform-origin: {:.0}px 100%; filter: firm() {look}; animation: pf-out{n}-{i} 0.5s ease-out both\"/>", head.x);
                }
            }
            _ => {}
        }
        let top = |filter: &str, more: &str| video(person, "", &format!("filter: firm(){filter}; {more}"));
        let edge = match edge {
            Some("sticker") => {
                css += &format!("@keyframes pf-lift{n} {{ from {{ transform: scale(1) }} 60% {{ transform: scale(1.055) }} to {{ transform: scale(1.04) }} }} ");
                let ink = self.get("line").unwrap_or("#ffffff");
                top(&format!(" contour({:.1}px {ink}) drop-shadow(0px {:.1}px {:.1}px #00000066)", u * 0.013, u * 0.008, u * 0.018), &format!("transform-origin: {:.0}px 100%; animation: pf-lift{n} 0.4s ease-out both", head.x))
            }
            Some("halo") => {
                let ink = self.get("line").unwrap_or("#ffe0a0");
                top(&format!(" drop-shadow(0px 0px {:.1}px {ink}) drop-shadow(0px 0px {:.1}px {ink})", u * 0.022, u * 0.07), fade) + &top("", "")
            }
            Some("neon") => {
                let ink = self.get("line").unwrap_or("#5cf2ff");
                css += &format!("@keyframes pf-lit{n} {{ 0% {{ opacity: 0 }} 12% {{ opacity: 1 }} 20% {{ opacity: 0.25 }} 34% {{ opacity: 1 }} 100% {{ opacity: 1 }} }} ");
                top(&format!(" contour({:.1}px {:.1}px {ink}) drop-shadow(0px 0px {:.1}px {ink})", u * 0.007, u * 0.013, u * 0.026), &format!("animation: pf-lit{n} 0.7s linear both")) + &top("", "")
            }
            Some("doodle") => {
                let ink = self.get("line").unwrap_or("#ffe14a");
                top(&format!(" contour({:.1}px {:.1}px 0.9 {ink})", u * 0.009, u * 0.016), fade)
            }
            _ if keep == "push" => top("", &format!("transform-origin: {:.1}px 100%; animation: pf-hold{n} 1.6s ease-out both", head.x)),
            _ => top("", ""),
        };
        if still {
            css += &format!("@keyframes pf-flash{n} {{ from {{ opacity: 0.85 }} to {{ opacity: 0 }} }} ");
            front += &format!("<div decorative{time} style=\"{lay}; background: #ffffff; animation: pf-flash{n} 0.28s ease-out both\"></div>");
        }
        let id = self.get("id").map_or(String::new(), |v| format!(" id=\"{v}\""));
        let style = if css.is_empty() { String::new() } else { format!("<style>{}</style>", css.trim_end()) };
        Ok(format!("{style}<div{id} style=\"position: absolute; left: 0px; top: 0px; width: {:.0}px; height: {:.0}px; overflow: hidden; {own}\">{base}{}</div>", size.width, size.height, if late || self.get("until").is_some() {
            let until = self.get("until").map_or(String::new(), |u| format!(" until=\"{u}\""));
            format!("<div{from}{until} style=\"{lay}; {}\">{back}{edge}{front}</div>", if late { "animation: fade 0.01s linear both" } else { "" })
        } else {
            back + &edge + &front
        }))
    }

    fn roomy(&self, seen: Seen, behind: Option<&str>) -> Seen {
        let words = match behind {
            Some("number") => self.get("value"),
            Some("word" | "name") => self.get("text"),
            Some("card") => None,
            _ => return seen,
        };
        let ways = words.map(|w| self.ways(w));
        let wide = self.film.width * if self.film.height > self.film.width { 0.62 } else { 0.42 };
        let room = |s: &Seen| match &ways {
            Some(w) => settled(s, w, self.get("label").is_some()).map(|p| p.1.score),
            None => boxed(s, wide, wide * 0.72).map(|r| r.width() / s.size.width),
        };
        let own = room(&seen).unwrap_or(0.0);
        let best = ASIDE.into_iter().filter_map(|d: f64| {
            let s = seen.moved(d)?;
            Some((room(&s)? * (1.0 - 1.4 * d.abs()), s))
        }).max_by(|a, b| a.0.total_cmp(&b.0));
        best.filter(|b| b.0 > own * 1.05).map_or(seen, |b| b.1)
    }

    fn ways(&self, words: &str) -> Vec<Vec<Line>> {
        let mut ruler = crate::film::Ruler::new(self.dir);
        let mut ways: Vec<Vec<Line>> = broken(words).into_iter().filter(|lines| !torn(lines)).map(|lines| {
            lines.into_iter().filter_map(|t| Some(Line { ink: ruler.ink(&t, &self.font, "900", false, "")?, ends: t.char_indices().map(|(i, c)| ruler.wide(&t[..i + c.len_utf8()], 1.0, &self.font, "900", false, "")).collect(), wide: ruler.wide(&t, 1.0, &self.font, "900", false, ""), text: t })).collect()
        }).collect();
        ways.retain(|w: &Vec<Line>| !w.is_empty());
        ways
    }

    fn set(&self, seen: &Seen, words: &str) -> Result<(Put, Vec<Line>), String> {
        let mut ways = self.ways(words);
        let (k, put) = settled(seen, &ways, self.get("label").is_some()).ok_or_else(|| {
            let b = seen.body();
            let other = ASIDE.iter().filter_map(|d| seen.moved(*d)).find(|s| settled(s, &ways, self.get("label").is_some()).is_some());
            if let Some(s) = other {
                return format!("\"{words}\" can't be read behind this person with focus=\"{:.0}% {:.0}%\". focus=\"{:.0}% {:.0}%\" leaves room for it", seen.focus.0 * 100.0, seen.focus.1 * 100.0, s.focus.0 * 100.0, s.focus.1 * 100.0);
            }
            let front = seen.face().map(|f| f.y1 + f.height() * 0.3).filter(|y| *y < seen.size.height * 0.75).map_or(String::new(), |y| format!(". Or put it in front, under the chin: <h1 style=\"position: absolute; left: 0px; top: {y:.0}px; width: {:.0}px; text-align: center\"> after the <around>", seen.size.width));
            format!("\"{words}\" can't be read behind this person: they stand at left {:.0} to {:.0} px, top {:.0} to {:.0} px of {:.0} x {:.0}. Take a shorter word, a wider clip, or another moment with at and until{front}", b.x0, b.x1, b.y0, b.y1, seen.size.width, seen.size.height)
        })?;
        Ok((put, ways.swap_remove(k)))
    }

    fn label(&self, seen: &Seen, text: &str, word: Rect, time: &str) -> String {
        let Size { width: w, height: h } = seen.size;
        let size = w.min(h) * if h > w { 0.056 } else { 0.07 };
        let wide = (w * 0.86).min(size * 0.62 * text.chars().count() as f64 + size * 1.6);
        let x = (word.center().x - wide / 2.0).clamp(w * 0.05, (w * 0.95 - wide).max(w * 0.05));
        let under = word.y1 + size * 0.55;
        let free = under + size * 1.8 < if h > w { h * 0.78 } else { h * 0.97 } && seen.worst(Rect::new(x, under, x + wide, under + size * 1.8)) < 0.35;
        let y = if free { under } else if h > w { h * 0.74 } else { h * 0.96 - size * 1.8 };
        format!("<p{time} style=\"position: absolute; left: {x:.0}px; top: {y:.0}px; width: {wide:.0}px; box-sizing: border-box; padding: {:.0}px {:.0}px; text-align: center; font-size: {size:.0}px; font-weight: 700; line-height: 1.15; border-radius: {:.0}px; background: var(--accent, #ffe14a); color: var(--on, #14151f); animation: rise 0.45s ease-out 0.35s both\">{text}</p>", size * 0.3, size * 0.5, size * 0.35)
    }

    fn rows(&self, css: &mut String, size: Size, from: &str, fade: &str) -> Result<String, String> {
        let text = self.get("text").ok_or("look=\"rows\" needs text=\"LISTEN\", the word that fills the ground")?;
        let c = self.inks(&["#1d2bff", "#ffffff"])?;
        let n = if size.height > size.width { 8 } else { 3 };
        let tall = size.height / n as f64;
        let mut ruler = crate::film::Ruler::new(self.dir);
        let px = tall * 1.18;
        let one = format!("{text}\u{a0}\u{a0}");
        let wide = ruler.wide(&one, 1.0, &self.font, "900", false, "") * px;
        let times = (size.width / wide).ceil() as usize + 2;
        css.push_str(&format!("@keyframes pf-row{} {{ from {{ transform: translateX(0px) }} to {{ transform: translateX({:.1}px) }} }} ", self.n, -wide));
        let all: String = (0..n).map(|i| {
            format!("<p decorative style=\"position: absolute; left: {:.0}px; top: {:.1}px; white-space: nowrap; font-size: {px:.1}px; font-weight: 900; line-height: {tall:.1}px; color: {}; opacity: {}; animation: pf-row{} {:.1}s linear infinite{}\">{}</p>", -wide * 0.37 * (i % 3) as f64, tall * i as f64, c[1], if i % 2 == 0 { 1.0 } else { 0.3 }, self.n, (wide / size.width * 9.0).max(3.0), if i % 2 == 0 { "" } else { " reverse" }, one.repeat(times))
        }).collect();
        Ok(format!("<div decorative{from} style=\"position: absolute; inset: 0px; overflow: hidden; background: {}; {fade}\">{all}</div>", c[0]))
    }

    fn speed_lines(&self, size: Size, head: Point, body: Rect) -> Result<String, String> {
        let c = self.inks(&["#ffffff"])?;
        let far = size.width.hypot(size.height);
        let clear = (body.width() / 2.0 * 1.12, (head.y - body.y0).max(size.height * 0.2) * 1.12);
        let dice = |i: usize, k: usize| ((i * 127 + k * 311) as f64 * 12.9898).sin().mul_add(43758.5453, 0.0).rem_euclid(1.0);
        let sets: String = (0..3).map(|s| {
            let lines: String = (0..44).map(|i| {
                let a = (i as f64 + dice(i, s) * 0.9) / 44.0 * std::f64::consts::TAU;
                let from = 1.0 + dice(i, s + 7) * 0.55;
                let half = 0.006 + dice(i, s + 13) * 0.014;
                let tip = (head.x + clear.0 * from * a.cos(), head.y + clear.1 * from * a.sin());
                let end = |b: f64| (head.x + far * b.cos(), head.y + far * b.sin());
                let (p, q) = (end(a - half), end(a + half));
                format!("M{:.0} {:.0}L{:.0} {:.0}L{:.0} {:.0}Z", tip.0, tip.1, p.0, p.1, q.0, q.1)
            }).collect();
            format!("<path d=\"{lines}\" fill=\"{}\" opacity=\"{{floor(t*12)%3 == {s} ? 0.92 : 0}}\"/>", c[0])
        }).collect();
        Ok(format!("<svg decorative viewBox=\"0 0 {:.0} {:.0}\" style=\"position: absolute; inset: 0px; width: 100%; height: 100%\">{sets}</svg>", size.width, size.height))
    }
}

fn counts(line: &str) -> bool {
    crate::figures::read(line, None).is_some_and(|f| !line[f.to..].contains(|c: char| c.is_ascii_digit()))
}

fn torn(lines: &[String]) -> bool {
    lines.windows(2).any(|w| w[0].ends_with(|c: char| c.is_ascii_digit()) && w[1].starts_with(|c: char| c.is_ascii_digit()))
}

fn inked(under: &[String]) -> Result<String, String> {
    let light = under.iter().map(|c| crate::style::color(c).map(crate::marks::lum)).collect::<Result<Vec<f64>, String>>()?;
    let worst = |own: f64| light.iter().map(|l| (l.max(own) + 0.05) / (l.min(own) + 0.05)).fold(f64::MAX, f64::min);
    Ok(if worst(1.0) >= worst(0.008) || worst(1.0) > 4.5 { "#ffffff" } else { "#14151f" }.into())
}

fn family(src: &str) -> String {
    let film = src.find("<film").and_then(|i| tag_end(&src[i + 1..]).map(|e| &src[i..i + 1 + e])).unwrap_or("");
    let found = film.split_once("font-family:").map(|x| x.1.split([';', '"']).next().unwrap_or("").split(',').next().unwrap_or("").trim().trim_matches('\'').to_string());
    found.filter(|f| !f.is_empty()).unwrap_or("Inter".into())
}

#[cfg(test)]
pub fn looks() -> Vec<String> {
    GROUND.iter().chain(&EDGE).chain(&BEHIND).chain(&["freeze"]).map(|l| l.to_string()).collect()
}

pub fn expand(src: &str, dir: &Path, bad: &mut Notes, told: &mut Vec<String>) -> String {
    if !src.contains("<around") {
        return src.to_string();
    }
    let film = src.find("<film").and_then(|i| tag_end(&src[i + 1..]).map(|e| attrs(&src[i + 5..i + 1 + e])));
    let side = |k: &str, or: f64| film.as_ref().and_then(|a| a.get(k)).and_then(|v| v.trim_end_matches("px").parse().ok()).unwrap_or(or);
    let size = Size::new(side("width", 1080.0), side("height", 1920.0));
    let own = family(src);
    let (mut out, mut rest, mut n) = (String::with_capacity(src.len() * 2), src, 0);
    while let Some(i) = rest.find("<around") {
        let tail = &rest[i + 7..];
        let Some(end) = tag_end(tail).filter(|_| tail.starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>')) else {
            out.push_str(&rest[..i + 7]);
            rest = tail;
            continue;
        };
        out.push_str(&rest[..i]);
        let head = tail[..end].trim_end();
        let body = &tail[end + 1..];
        let (inner, after) = if head.ends_with('/') { ("", body) } else { body.find("</around>").map_or(("", body), |k| (&body[..k], &body[k + 9..])) };
        n += 1;
        let a = attrs(head.trim_end_matches('/'));
        let font = a.get("font").map_or(own.clone(), |f| f.to_string());
        match (Tag { a, inner, n, dir, film: size, font }).make(told) {
            Ok(h) => out += &h,
            Err(m) => bad.push(("<around>".into(), m)),
        }
        let lost = if out.ends_with("</div>") && !inner.trim().is_empty() { 0 } else { inner.matches('\n').count() };
        out.push_str(&"\n".repeat(tail[..end].matches('\n').count() + lost));
        rest = after;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(size: Size, person: Rect) -> Seen {
        let (w, h) = (96usize, (96.0 * size.height / size.width) as usize);
        let k = w as f64 / size.width;
        let frame: Vec<u8> = (0..w * h).map(|i| if person.contains(Point::new((i % w) as f64 / k, (i / w) as f64 / k)) { 255 } else { 0 }).collect();
        Seen::new(Masks::new(w, h, &[&frame]), (size.width, size.height), size, None, &[]).unwrap()
    }

    fn line(text: &str) -> Line {
        let wide = text.chars().count() as f64 * 0.66;
        Line { text: text.into(), ends: (1..=text.chars().count()).map(|c| c as f64 * 0.66).collect(), ink: Rect::new(0.02, 0.14, wide - 0.02, 0.86), wide }
    }

    #[test]
    fn a_number_stays_in_one_line_and_only_a_line_with_one_number_counts_up() {
        let whole = |v: &str| broken(v).into_iter().filter(|l| !torn(l)).collect::<Vec<_>>();
        assert!(whole("12 000").iter().all(|l| l.len() == 1) && whole("3.5 km").iter().any(|l| l.len() == 2));
        assert!(["3.5 km", "87%", "12 000", "$48,250"].iter().all(|v| counts(v)) && ["km", "24/7"].iter().all(|v| !counts(v)));
    }

    #[test]
    fn no_number_no_first_or_last_letter_and_no_short_word_is_hidden() {
        for size in [Size::new(1280.0, 720.0), Size::new(1080.0, 1920.0)] {
            for x in [0.2, 0.35, 0.5, 0.65] {
                let person = Rect::new(size.width * (x - 0.13), size.height * 0.2, size.width * (x + 0.13), size.height);
                let s = seen(size, person);
                for text in ["87%", "4,200", "5kg", "LISTEN", "Megan", "Two people", "up"] {
                    let Some((_, put)) = settled(&s, &[vec![line(text)]], false) else { continue };
                    let n = text.chars().count();
                    let hidden: Vec<f64> = (0..n).map(|c| s.worst(Rect::new(put.box_.x0 + put.box_.width() * c as f64 / n as f64, put.box_.y0, put.box_.x0 + put.box_.width() * (c + 1) as f64 / n as f64, put.box_.y1))).collect();
                    assert!(ends_of_words(text).iter().zip(&hidden).all(|(c, h)| !c || *h <= 0.22), "{text} at {x}: {hidden:?}");
                    assert!(exact(text).iter().zip(&hidden).all(|(c, h)| !c || *h <= 0.08), "{text} at {x}: {hidden:?}");
                    assert!(n > 3 || hidden.iter().sum::<f64>() / n as f64 <= 0.17, "{text} at {x}: {hidden:?}");
                    assert!(put.box_.x0 >= size.width * 0.03 && put.box_.x1 <= size.width * 0.97, "{text} at {x}: {:?}", put.box_);
                }
            }
        }
    }

    #[test]
    fn the_face_leads_the_cut_and_two_people_are_asked_for() {
        let (clip, tall) = ((1920.0, 1080.0), Size::new(1080.0, 1920.0));
        let frame: Vec<u8> = (0..96 * 54).map(|i| if (20..90).contains(&(i % 96)) { 255 } else { 0 }).collect();
        let made = |focus: Option<(f64, f64)>, faces: &[Rect]| Seen::new(Masks::new(96, 54, &[&frame]), clip, tall, focus, faces);
        let (one, other) = (Rect::new(0.3, 0.2, 0.4, 0.4), Rect::new(0.75, 0.2, 0.85, 0.4));
        let s = made(None, &[one]).unwrap();
        assert!((s.head().x - 540.0).abs() < 2.0 && s.cut().is_none(), "{:?}", s.head());
        let Err(m) = made(None, &[one, other]) else { panic!("two people fit into an upright film") };
        assert!(m.contains("2 people") && m.contains("focus=\"28% 50%\" for the one on the left") && m.contains("on the right"), "{m}");
        assert!(made(Some((0.28, 0.5)), &[one, other]).unwrap().cut().is_none());
        assert!(made(Some((0.1, 0.5)), &[one, other]).unwrap().cut().is_some());
        let aside = made(None, &[one]).unwrap().moved(0.14).unwrap();
        assert!((aside.head().x - 540.0 + 0.14 * 1080.0).abs() < 2.0 && aside.cut().is_none());
        assert!(made(None, &[one]).unwrap().moved(0.45).is_none());
        let plain = made(None, &[one]).unwrap();
        let above = Rect::new(500.0, 0.0, 580.0, 60.0);
        let head: Vec<u8> = (0..96 * 54).map(|i| if i / 96 >= 3 { 255 } else { 0 }).collect();
        let own = |grown| Seen { masks: Masks::new(96, 54, &[&head]), grown, ..made(None, &[one]).unwrap() }.worst(above);
        assert!(plain.grown == (1.0, 0.0) && own((1.0, 0.0)) < 0.01 && own((1.04, 14.0)) > 0.3, "a sticker is larger than the person");
        assert!(Seen::new(Masks::new(96, 54, &[&frame]), clip, Size::new(1920.0, 1080.0), None, &[one, other]).is_ok());
    }

    #[test]
    fn a_word_takes_the_colour_that_reads_on_its_ground() {
        let on = |c: &[&str]| inked(&c.iter().map(|c| c.to_string()).collect::<Vec<_>>()).unwrap();
        assert_eq!([on(&[]), on(&["#1d2bff", "#6a5cff"]), on(&["#ffc531", "#ff9d1f"]), on(&["#ff5a36", "#ffb03a"])], ["#ffffff", "#ffffff", "#14151f", "#14151f"]);
    }

    #[test]
    fn a_word_has_no_place_behind_a_person_who_fills_the_picture() {
        let size = Size::new(1280.0, 720.0);
        assert!(settled(&seen(size, Rect::new(0.0, 0.0, 1280.0, 720.0)), &[vec![line("LISTEN")]], false).is_none());
        assert!(boxed(&seen(size, Rect::new(0.0, 0.0, 1280.0, 720.0)), 400.0, 300.0).is_none());
    }
}
