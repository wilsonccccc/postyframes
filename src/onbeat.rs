use crate::pulse::{Pulse, Song};
use crate::tags::{scan, Tag};
use std::ops::Range;
use std::path::Path;

type Notes = Vec<(String, String)>;

const CLEAR: f64 = 3.0;
const BLOCK: f64 = 0.05;

fn seconds(v: &str) -> Option<f64> {
    let v = v.trim();
    v.parse::<f64>().ok().or_else(|| crate::style::seconds(v).ok().filter(|_| crate::pulse::said(v).is_none())).filter(|t| t.is_finite() && *t >= 0.0)
}

fn short(t: f64) -> String {
    format!("{:.4}", t).trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn beats(long: f64, period: f64) -> f64 {
    let whole = (long / period).max(1.0);
    [4.0, 2.0].into_iter().map(|by| ((whole / by).round() * by, 0.12)).find(|(n, most)| *n > 0.0 && (n / whole - 1.0).abs() <= *most).map_or(whole.round(), |x| x.0)
}

pub fn places(all: &[f64], period: f64, long: f64) -> Vec<f64> {
    let most = (long / period * 2.0).round() as i64 - 1;
    let mut last = -1;
    let mut was = f64::MIN;
    all.iter().map(|t| {
        if *t < 0.03 {
            return *t;
        }
        let whole = (t / period).round() as i64 * 2;
        let near = |k: i64| (k as f64 * period / 2.0 - t).abs();
        let k = if whole > last { whole } else if t - was < 0.08 { last } else { last + 1 };
        let k = if k > most { most } else { k };
        if near(k) > period * 1.05 || k <= 0 {
            was = *t;
            return *t;
        }
        (last, was) = (last.max(k), *t);
        k as f64 * period / 2.0
    }).collect()
}

fn over(enter: Option<String>, first: bool) -> f64 {
    let Some(v) = enter.filter(|_| !first) else { return 0.0 };
    let mut words = v.split_whitespace();
    let usual = match words.next() {
        None | Some("cut") => return 0.0,
        Some("cells") => 0.45,
        Some(w) => crate::turns::named(w).map_or(0.5, |t| t.1),
    };
    words.filter(|w| w.ends_with('s')).find_map(seconds).unwrap_or(usual)
}

fn lift(level: &[f64], t: f64, long: f64) -> f64 {
    let at = |a: f64, b: f64| {
        let (a, b) = (((a / BLOCK).max(0.0)) as usize, ((b / BLOCK) as usize).min(level.len()));
        if a >= b { 0.0 } else { level[a..b].iter().sum::<f64>() / (b - a) as f64 }
    };
    let up = |w: f64| 10.0 * ((at(t, t + w) + 1e-7) / (at(t - w, t) + 1e-7)).log10();
    up(long * 8.0).min(24.0) + 0.5 * up(long * 2.0).min(24.0)
}

fn rise(level: &[f64], p: &Pulse, from: f64) -> Option<(f64, f64)> {
    let end = level.len() as f64 * BLOCK;
    let first = p.first + ((from - p.first) / p.period - 0.02).ceil().max(0.0) * p.period;
    (0..).map(|k| first + k as f64 * p.period).take_while(|t| *t < end - 4.0 * p.period).filter(|t| *t >= 4.0 * p.period).map(|t| (t, lift(level, t, p.period) / 1.5)).max_by(|a, b| a.1.total_cmp(&b.1))
}

fn strong(level: &[f64], p: &Pulse) -> f64 {
    let end = (level.len() as f64 * BLOCK).min(60.0);
    let hit = |t: f64| { let k = (t / BLOCK) as usize; (level.get(k + 1).copied().unwrap_or(0.0) - level.get(k.saturating_sub(1)).copied().unwrap_or(0.0)).max(0.0) };
    let sum = |b: usize| (0..).map(|k| p.first + (b + k * 4) as f64 * p.period).take_while(|t| *t < end).map(hit).sum::<f64>();
    let all: Vec<f64> = (0..4).map(sum).collect();
    let k = (0..4).max_by(|a, b| all[*a].total_cmp(&all[*b])).unwrap_or(0);
    if all[k] > all[0] * 1.15 { k as f64 } else { 0.0 }
}

pub fn fit(src: &str, dir: &Path, bad: &mut Notes) -> (String, Notes) {
    let mut notes = vec![];
    if !src.contains("beat=") && !src.contains("drop=") {
        return (src.into(), notes);
    }
    let mut tags = vec![];
    scan(src, 0, &mut tags, &mut vec![], &mut vec![]);
    let own = |t: &Tag, k: &str| t.attrs.iter().find(|a| a.name == k).map(|a| src[a.value.clone()].to_string());
    let Some(film) = tags.iter().position(|t| t.name == "film") else { return (src.into(), notes) };
    let auto = match own(&tags[film], "beat").as_deref() {
        None => false,
        Some("auto") => true,
        Some(v) => {
            bad.push(("film".into(), format!("beat=\"{v}\": write beat=\"auto\", so scenes and entrances move to the beats of the music, or leave it out")));
            return (src.into(), notes);
        }
    };
    let songs: Vec<usize> = (0..tags.len()).filter(|i| tags[*i].name == "audio" && tags[*i].up == Some(film)).collect();
    let song = songs.iter().copied().find(|i| own(&tags[*i], "drop").is_some()).or(songs.first().copied());
    let drop = song.and_then(|i| own(&tags[i], "drop"));
    if !auto && drop.is_none() {
        return (src.into(), notes);
    }
    let Some(song) = song else {
        bad.push(("film".into(), "beat=\"auto\" needs music for the whole film, beside the scenes: <film beat=\"auto\"><audio src=\"music.mp3\"/><scene …>. `postyframes music` finds some".into()));
        return (src.into(), notes);
    };
    let name = own(&tags[song], "src").unwrap_or_default();
    let (file, tag, long) = match crate::sound::file(dir, &name) {
        Ok(f) => f,
        Err(_) => return (src.into(), notes),
    };
    let skip = own(&tags[song], "skip").and_then(|v| seconds(&v)).unwrap_or(0.0);
    let late = own(&tags[song], "start").and_then(|v| seconds(&v)).unwrap_or(0.0);
    let tempo = own(&tags[song], "tempo").and_then(|v| v.parse::<f64>().ok()).filter(|t| (30.0..=240.0).contains(t));
    let heard = Song { src: name.clone(), file: file.clone(), tag, start: 0.0, end: long, skip, turn: None, tempo };
    let p = match crate::sound::pulse(&heard) {
        Ok(p) => p,
        Err(m) => {
            bad.push(("audio".into(), format!("{} can't follow \"{name}\": {m}. Take other music, or write the seconds yourself", if auto { "beat=\"auto\"" } else { "drop" })));
            return (src.into(), notes);
        }
    };
    let level = match crate::sound::level(&file, tag, skip) {
        Ok(l) => l,
        Err(m) => {
            bad.push(("audio".into(), m));
            return (src.into(), notes);
        }
    };
    let mut put: Vec<(Range<usize>, String)> = vec![];
    let mut starts: Vec<(usize, Option<f64>)> = vec![];
    let mut now = Some(0.0);
    let mut calm = true;
    for s in (0..tags.len()).filter(|i| tags[*i].name == "scene" && tags[*i].up == Some(film)) {
        starts.push((s, now));
        let Some(a) = tags[s].attrs.iter().find(|a| a.name == "duration") else { continue };
        let v = &src[a.value.clone()];
        let said = match crate::pulse::said(v) {
            Some(crate::pulse::Said::Beats(n)) => Some(n * p.period),
            _ => seconds(v),
        };
        let Some(d) = said.filter(|d| *d > 0.0) else {
            (now, calm) = (None, false);
            continue;
        };
        if !auto || crate::pulse::said(v).is_some() {
            now = now.map(|t| t + d);
            continue;
        }
        let into = over(own(&tags[s], "enter"), starts.len() == 1);
        let n = beats((d - into).max(p.period), p.period);
        put.push((a.value.clone(), if calm { format!("{}s", short(n * p.period + into)) } else { format!("{} beats", short(n)) }));
        if calm {
            let inside: Vec<Range<usize>> = (0..tags.len()).filter(|i| tags[*i].open.start > tags[s].open.start && tags[*i].open.start < tags[s].end && !["voice", "audio", "captions"].contains(&tags[*i].name.as_str())).flat_map(|i| tags[i].attrs.iter().filter(|a| a.name == "at" || a.name == "until").map(|a| a.value.clone())).filter(|r| seconds(&src[r.clone()]).is_some()).collect();
            let mut times: Vec<f64> = inside.iter().filter_map(|r| seconds(&src[r.clone()])).collect();
            times.sort_by(f64::total_cmp);
            times.dedup();
            let to: Vec<f64> = places(&times.iter().map(|t| (t - into).max(0.0)).collect::<Vec<_>>(), p.period, n * p.period).into_iter().zip(&times).map(|(b, t)| if t - into < 0.03 { *t } else { b + into }).collect();
            for r in inside {
                let t = seconds(&src[r.clone()]).unwrap_or(0.0);
                if let Some(k) = times.iter().position(|x| *x == t).filter(|k| (to[*k] - t).abs() > 1e-4) {
                    put.push((r, format!("{}s", short(to[k]))));
                }
            }
        }
        now = now.map(|t| t + n * p.period);
        calm = true;
    }
    let (mut begin, mut led) = (skip, false);
    if let Some(who) = &drop {
        let bare = who.trim().trim_start_matches('#');
        let scene = starts.iter().find(|(s, _)| own(&tags[*s], "id").as_deref() == Some(bare));
        let Some((_, at)) = scene else {
            let ids: Vec<String> = starts.iter().filter_map(|(s, _)| own(&tags[*s], "id")).collect();
            bad.push(("audio".into(), format!("drop=\"{who}\" is the id of the scene on which the music gets strong. {}", if ids.is_empty() { "No scene has an id".into() } else { format!("There are: {}", ids.join(", ")) })));
            return (src.into(), notes);
        };
        let Some(at) = at else {
            bad.push(("audio".into(), format!("drop=\"{who}\": a scene before it has no fixed length (voice, video or story), so its beginning is not known yet. Write the seconds of these scenes")));
            return (src.into(), notes);
        };
        let from = at - late;
        match rise(&level, &p, from.max(0.0)).filter(|r| r.1 >= CLEAR) {
            Some((t, _)) => (begin, led) = (skip + (t - from).max(0.0), true),
            None => {
                let best = rise(&level, &p, 0.0);
                notes.push(("audio".into(), format!("drop=\"{who}\": \"{name}\" does not get clearly stronger anywhere after {from:.1} s{}, so no scene got the drop. {}", if skip > 0.0 { " of the part that plays" } else { "" }, best.filter(|b| b.1 >= CLEAR).map_or("Take music that builds up, or leave drop out".into(), |b| format!("Its strongest rise is at {:.1} s: let #{bare} begin before that, or take other music", b.0 + skip)))));
            }
        }
    }
    if auto && !led {
        begin = skip + (p.first + strong(&level, &p) * p.period + late).rem_euclid(4.0 * p.period);
    }
    if (begin - skip).abs() > 1e-3 {
        match tags[song].attrs.iter().find(|a| a.name == "skip") {
            Some(a) => put.push((a.value.clone(), format!("{}s", short(begin)))),
            None => put.push((tags[song].open.start + 6..tags[song].open.start + 6, format!(" skip=\"{}s\"", short(begin)))),
        }
    }
    put.sort_by_key(|p| std::cmp::Reverse(p.0.start));
    let mut out = src.to_string();
    for (r, text) in put {
        out.replace_range(r, &text);
    }
    (out, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_gets_whole_bars_when_that_is_near() {
        assert_eq!([4.1, 3.0, 0.9, 0.2, 5.2].map(|t| beats(t, 0.5)), [8.0, 6.0, 2.0, 1.0, 10.0]);
    }

    #[test]
    fn times_go_to_beats_and_keep_their_order() {
        assert_eq!(places(&[0.0, 0.4, 0.6, 1.3, 1.9], 0.5, 2.0), [0.0, 0.5, 0.75, 1.5, 1.75]);
        assert_eq!(places(&[1.0, 1.04], 0.5, 4.0), [1.0, 1.0]);
    }

    #[test]
    fn the_strongest_rise_is_found_on_its_beat() {
        let p = Pulse { period: 0.5, first: 0.1, loose: 0.0 };
        let level: Vec<f64> = (0..800).map(|k| if k as f64 * BLOCK < 16.1 { 0.01 } else { 0.2 }).collect();
        let (t, up) = rise(&level, &p, 3.0).unwrap();
        assert!((t - 16.1).abs() < 0.06 && up > 10.0, "{t} {up}");
        assert!(rise(&level, &p, 21.0).unwrap().1 < CLEAR);
    }
}
