use crate::trim;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Cam {
    pub src: String,
    pub name: String,
    pub late: (f64, f64),
    pub spot: Option<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub cam: usize,
    pub at: f64,
}

pub fn name(src: &str) -> String {
    Path::new(src).file_stem().map_or(src.to_string(), |s| s.to_string_lossy().to_string())
}

fn percent(v: &str) -> Option<f64> {
    v.strip_suffix('%')?.parse::<f64>().ok().filter(|v| (0.0..=100.0).contains(v)).map(|v| v / 100.0)
}

fn time(v: &str) -> Option<f64> {
    v.strip_suffix("ms").and_then(|v| v.parse::<f64>().ok()).map(|v| v / 1000.0).or_else(|| v.strip_suffix('s')?.parse().ok()).filter(|v: &f64| v.is_finite())
}

pub fn read(with: &str) -> Result<Vec<Cam>, String> {
    let how = "write each camera as its file, the moment of it that belongs to 0 s of src, and where its picture is cut: with=\"guest.mp4 1.24s 40% 50% | wide.mp4 -0.4s\". postyframes start host.mp4 guest.mp4 wide.mp4 finds the moments by their sound";
    let mut all: Vec<Cam> = vec![];
    for one in with.split('|').map(str::trim).filter(|o| !o.is_empty()) {
        let mut words: Vec<&str> = one.split_whitespace().collect();
        let mut spot = vec![];
        while let Some(p) = words.last().and_then(|w| percent(w)) {
            spot.insert(0, p);
            words.pop();
        }
        let mut late = vec![];
        while let Some(t) = words.last().and_then(|w| time(w)) {
            late.insert(0, t);
            words.pop();
            if words.last() == Some(&"to") {
                words.pop();
            }
        }
        let src = words.join(" ");
        let (late, spot) = match (&late[..], &spot[..]) {
            _ if src.is_empty() => return Err(format!("\"{one}\" names no file: {how}")),
            ([a], _) if spot.len() <= 2 => ((*a, *a), &spot[..]),
            ([a, b], _) if spot.len() <= 2 => ((*a, *b), &spot[..]),
            _ => return Err(format!("\"{one}\" is not clear: {how}")),
        };
        all.push(Cam { name: name(&src), src, late, spot: spot.first().map(|x| (*x, *spot.get(1).unwrap_or(&0.5))) });
    }
    if all.is_empty() { Err(how.to_string()) } else { Ok(all) }
}

pub fn show(list: &str, src: &str, cams: &[Cam]) -> Result<Vec<Shown>, String> {
    let names: Vec<(String, &str)> = std::iter::once((name(src), src)).chain(cams.iter().map(|c| (c.name.clone(), c.src.as_str()))).collect();
    let mut all: Vec<Shown> = vec![];
    for one in list.split('|').map(str::trim).filter(|o| !o.is_empty()) {
        let (who, at) = one.rsplit_once(char::is_whitespace).and_then(|(a, b)| Some((a.trim(), time(b)?))).ok_or_else(|| format!("\"{one}\" is not clear: write which camera is seen from which second of src on, like show=\"{} 0s | {} 4.2s\"", names[0].0, names[names.len() - 1].0))?;
        let hit: Vec<usize> = (0..names.len()).filter(|i| names[*i].0 == who || names[*i].1 == who).collect();
        let cam = match hit[..] {
            [i] => i,
            [] => return Err(format!("there is no camera \"{who}\": {}", names.iter().map(|n| n.0.as_str()).collect::<Vec<_>>().join(", "))),
            _ => return Err(format!("\"{who}\" is the name of two cameras. Write the whole file name, like {}", names[hit[0]].1)),
        };
        if let Some(last) = all.last().filter(|l| l.at >= at) {
            return Err(format!("\"{one}\" comes after {:.2}s in the list. Write the moments in their order", last.at));
        }
        all.push(Shown { cam, at });
    }
    if all.is_empty() { Err("the list is empty".into()) } else { Ok(all) }
}

impl Cam {
    pub fn moment(&self, t: f64, long: f64) -> f64 {
        t + self.late.0 + (self.late.1 - self.late.0) * (t / long.max(1.0)).clamp(0.0, 1.0)
    }
}

pub fn split(pieces: &[trim::Piece], shown: &[Shown], fps: f64) -> Vec<(usize, trim::Piece, usize)> {
    let seen = |t: f64| shown.iter().rfind(|s| s.at <= t + 1e-6).or(shown.first()).map_or(0, |s| s.cam);
    let mut out = vec![];
    for (n, p) in pieces.iter().enumerate() {
        let frames = (p.long * fps).round().max(1.0) as usize;
        let mut at = 0;
        while at < frames {
            let cam = seen(p.from + at as f64 / fps);
            let next = (at + 1..frames).find(|i| seen(p.from + *i as f64 / fps) != cam).unwrap_or(frames);
            let far = at as f64 / fps;
            let long = if next == frames { p.long - far } else { (next - at) as f64 / fps };
            out.push((cam, trim::Piece { at: p.at + far, from: p.from + far, long, said: p.said.clone(), level: p.level }, n));
            at = next;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cameras_are_read_with_their_moment_and_place() {
        let all = read("my guest.mp4 1.24s 40% 50% | b/wide.mp4 -0.4s to -0.31s").unwrap();
        assert_eq!((all[0].src.as_str(), all[0].name.as_str(), all[0].late, all[0].spot), ("my guest.mp4", "my guest", (1.24, 1.24), Some((0.4, 0.5))));
        assert_eq!((all[1].name.as_str(), all[1].late, all[1].spot), ("wide", (-0.4, -0.31), None));
        assert!((all[1].moment(50.0, 100.0) - 49.645).abs() < 1e-9);
        for bad in ["", "guest.mp4", "1.2s", "guest.mp4 1s 2s 3s"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        let seen = show("host 0s | my guest 4.2s | b/wide.mp4 6s", "host.mp4", &all).unwrap();
        assert_eq!(seen.iter().map(|s| s.cam).collect::<Vec<_>>(), [0, 1, 2]);
        assert!(show("host 0s | anna 4s", "host.mp4", &all).unwrap_err().contains("host, my guest, wide"));
        assert!(show("host 4s | wide 2s", "host.mp4", &all).unwrap_err().contains("order"));
    }

    #[test]
    fn a_piece_is_split_where_the_camera_changes_and_loses_no_frame() {
        let piece = |at, from, long| trim::Piece { at, from, long, ..Default::default() };
        let shown = [Shown { cam: 0, at: 0.0 }, Shown { cam: 1, at: 1.0 }, Shown { cam: 0, at: 6.02 }];
        let parts = split(&[piece(0.0, 0.5, 2.0), piece(2.0, 5.0, 2.0)], &shown, 30.0);
        assert_eq!(parts.iter().map(|p| (p.0, p.2)).collect::<Vec<_>>(), [(0, 0), (1, 0), (1, 1), (0, 1)]);
        assert_eq!(parts.iter().map(|p| (p.1.long * 30.0).round() as usize).sum::<usize>(), 120);
        assert!((parts[1].1.from - 1.0).abs() < 1e-6 && (parts[3].1.at - 3.0333).abs() < 0.001);
    }
}
