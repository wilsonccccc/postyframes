use crate::cams::Shown;
use crate::{face, sound, trim};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const PACE: f64 = 100.0;
const LOOKS: f64 = 15.0;
const TALL: f64 = 72.0;
const NEAR: i32 = 3;

const SHADES: usize = 18;

pub struct Heard {
    pub level: Vec<f32>,
    turn: Vec<[f32; 4]>,
    shade: Vec<[f32; SHADES]>,
}

fn turned(re: &mut [f64], im: &mut [f64], back: bool) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let half = size / 2;
        let step = std::f64::consts::TAU / size as f64 * if back { 1.0 } else { -1.0 };
        let round: Vec<(f64, f64)> = (0..half).map(|k| (step * k as f64).sin_cos()).collect();
        for at in (0..n).step_by(size) {
            for (k, (s, c)) in round.iter().enumerate() {
                let (a, b) = (at + k, at + k + half);
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y;
            }
        }
        size *= 2;
    }
}

pub fn heard(file: &Path) -> Result<Heard, String> {
    let shown = file.display();
    let made = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", sound::MEDIA, "-i"]).arg(file).args(["-map", "0:a:0", "-af", "aresample=8000:async=1:first_pts=0,highpass=f=90", "-ac", "1", "-f", "f32le", "-"]).output().map_err(|_| "ffmpeg was not found")?;
    let wave: Vec<f32> = made.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    if wave.len() < 8000 {
        return Err(format!("{shown} has no sound. Cameras are lined up by what they all hear, so each file needs its own sound track"));
    }
    Ok(of(&wave))
}

fn of(wave: &[f32]) -> Heard {
    let cuts = [400.0f32, 1000.0, 2000.0].map(|f| 1.0 - (-std::f32::consts::TAU * f / 8000.0).exp());
    let mut low = [0.0f32; 3];
    let (mut level, mut bands) = (vec![], vec![]);
    for part in wave.chunks(80) {
        let (mut sum, mut each) = (0.0f32, [0.0f32; 4]);
        for v in part {
            low.iter_mut().zip(cuts).for_each(|(l, k)| *l += (v - *l) * k);
            let split = [low[0], low[1] - low[0], low[2] - low[1], v - low[2]];
            each.iter_mut().zip(split).for_each(|(e, s)| *e += s * s);
            sum += v * v;
        }
        let n = part.len() as f32;
        level.push(10.0 * (sum / n).max(1e-10).log10());
        bands.push(each.map(|e| (e / n + 1e-7).ln()));
    }
    let edges: Vec<usize> = (0..=SHADES).map(|k| (3.0 * (120.0f64 / 3.0).powf(k as f64 / SHADES as f64)).round() as usize + k / 2).collect();
    let shade = (0..level.len()).map(|i| {
        let mut re: Vec<f64> = (0..256).map(|k| wave.get(i * 80 + k).map_or(0.0, |v| *v as f64) * (0.5 - 0.5 * (std::f64::consts::TAU * k as f64 / 256.0).cos())).collect();
        let mut im = vec![0.0; 256];
        turned(&mut re, &mut im, false);
        let all: [f32; SHADES] = std::array::from_fn(|b| {
            let (from, to) = (edges[b].min(126), edges[b + 1].clamp(edges[b].min(126) + 1, 128));
            ((from..to).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f64>() / (to - from) as f64 + 1e-7).ln() as f32
        });
        let mean = all.iter().sum::<f32>() / SHADES as f32;
        all.map(|v| v - mean)
    }).collect();
    let turn = (0..bands.len()).map(|i| {
        let (a, b) = (&bands[i.saturating_sub(2)], &bands[(i + 2).min(bands.len() - 1)]);
        std::array::from_fn(|k| (b[k] - a[k]).clamp(-3.0, 3.0))
    }).collect();
    Heard { level, turn, shade }
}

pub fn late(a: &Heard, b: &Heard) -> Option<(f64, f64)> {
    let (n, m) = (a.turn.len(), b.turn.len());
    let size = (n + m).next_power_of_two();
    let (mut re, mut im) = (vec![0.0; size], vec![0.0; size]);
    for k in 0..4 {
        let (mut ar, mut ai) = (vec![0.0; size], vec![0.0; size]);
        a.turn.iter().enumerate().for_each(|(i, v)| ar[i] = v[k] as f64);
        b.turn.iter().enumerate().for_each(|(i, v)| ai[i] = v[k] as f64);
        turned(&mut ar, &mut ai, false);
        for i in 0..size {
            let j = (size - i) % size;
            let (xr, xi) = ((ar[i] + ar[j]) / 2.0, (ai[i] - ai[j]) / 2.0);
            let (yr, yi) = ((ai[i] + ai[j]) / 2.0, (ar[j] - ar[i]) / 2.0);
            re[i] += yr * xr + yi * xi;
            im[i] += yi * xr - yr * xi;
        }
    }
    turned(&mut re, &mut im, true);
    let power = |h: &Heard| {
        let mut sum = vec![0.0f64];
        h.turn.iter().for_each(|v| sum.push(sum[sum.len() - 1] + v.iter().map(|x| (x * x) as f64).sum::<f64>()));
        sum
    };
    let (pa, pb) = (power(a), power(b));
    let least = (n.min(m) / 5).max(300) as i64;
    let score = |lag: i64| {
        let (from, to) = ((-lag).max(0), (m as i64 - lag).min(n as i64));
        if to - from < least {
            return 0.0;
        }
        let of = |p: &[f64], s: i64| p[(to + s) as usize] - p[(from + s) as usize];
        re[lag.rem_euclid(size as i64) as usize] / size as f64 / (of(&pa, 0) * of(&pb, lag)).sqrt().max(1e-9)
    };
    let (best, top) = (least - n as i64..m as i64 - least + 1).map(|l| (l, score(l))).max_by(|a, b| a.1.total_cmp(&b.1))?;
    let next = (least - n as i64..m as i64 - least + 1).filter(|l| (l - best).abs() > 50).map(score).fold(0.0, f64::max);
    let (x, y) = (score(best - 1), score(best + 1));
    let part = if x + y - 2.0 * top < -1e-12 { (0.5 * (x - y) / (x + y - 2.0 * top)).clamp(-0.5, 0.5) } else { 0.0 };
    (top > 0.08 && top > next * 1.5).then_some(((best as f64 + part) / PACE, top))
}

struct Patch<'a> {
    px: &'a [u8],
    w: i32,
    h: i32,
}

impl Patch<'_> {
    fn at(&self, x: i32, y: i32) -> f32 {
        self.px[(y.clamp(0, self.h - 1) * self.w + x.clamp(0, self.w - 1)) as usize] as f32
    }
}

fn stir(a: &Patch, b: &Patch, (x0, y0, x1, y1): (i32, i32, i32, i32)) -> f32 {
    let n = ((x1 - x0) * (y1 - y0)).max(1) as f32;
    let mean = |p: &Patch, dx: i32, dy: i32| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| p.at(x + dx, y + dy)).sum::<f32>() / n;
    let mb = mean(b, 0, 0);
    let spread = ((y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| (b.at(x, y) - mb).powi(2)).sum::<f32>() / n).sqrt();
    let mut best = f32::MAX;
    for dy in -NEAR..=NEAR {
        for dx in -NEAR..=NEAR {
            let ma = mean(a, dx, dy);
            let mut sum = 0.0;
            for y in y0..y1 {
                for x in x0..x1 {
                    sum += ((a.at(x + dx, y + dy) - ma) - (b.at(x, y) - mb)).abs();
                }
            }
            best = best.min(sum / n);
        }
    }
    best / spread.max(4.0)
}

pub fn mouth(file: &Path, (w, h): (f64, f64), long: f64) -> Result<Option<Vec<[f32; 2]>>, String> {
    let looks = face::faces(file, 0.0, long)?;
    let Some((typical, _, _)) = face::group(file, 0.0, long) else { return Ok(None) };
    let near = |v: f64, most: f64| v.clamp(0.0, most);
    let (x0, x1) = (near((typical.x - typical.w * 0.8) * w, w), near((typical.x + typical.w * 1.8) * w, w));
    let (y0, y1) = (near((typical.y - typical.h * 0.6) * h, h), near((typical.y + typical.h * 1.7) * h, h));
    let k = TALL / (typical.h * h);
    let (pw, ph) = (((x1 - x0) * k).round().max(8.0) as usize, ((y1 - y0) * k).round().max(8.0) as usize);
    let cut = format!("fps={LOOKS},crop={:.0}:{:.0}:{x0:.0}:{y0:.0},scale={pw}:{ph}:flags=area,format=gray", x1 - x0, y1 - y0);
    let mut run = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", sound::MEDIA, "-i"]).arg(file).args(["-an", "-vf", &cut, "-f", "rawvideo", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "ffmpeg was not found")?;
    let mut from = run.stdout.take().ok_or("ffmpeg gave no pictures")?;
    let (mut old, mut now) = (vec![0u8; pw * ph], vec![0u8; pw * ph]);
    let mut out = vec![];
    let mut next = 0;
    let mut held = typical;
    while from.read_exact(&mut now).is_ok() {
        let t = out.len() as f64 / LOOKS;
        while next < looks.len() && looks[next].at <= t {
            let f = looks[next];
            if (f.x - typical.x).abs() < typical.w && (f.y - typical.y).abs() < typical.h && (f.h / typical.h - 1.0).abs() < 0.6 {
                held = f;
            }
            next += 1;
        }
        let zone = |l: f64, t: f64, r: f64, b: f64| {
            let (x, y) = (|v: f64| (((held.x + held.w * v) * w - x0) * k).round() as i32, |v: f64| (((held.y + held.h * v) * h - y0) * k).round() as i32);
            (x(l), y(t), x(r), y(b))
        };
        let (a, b) = (Patch { px: &old, w: pw as i32, h: ph as i32 }, Patch { px: &now, w: pw as i32, h: ph as i32 });
        out.push(if out.is_empty() { [0.0; 2] } else { [stir(&a, &b, zone(0.25, 0.62, 0.75, 0.98)), stir(&a, &b, zone(0.15, 0.15, 0.85, 0.5))] });
        std::mem::swap(&mut old, &mut now);
    }
    let _ = run.wait();
    Ok(Some(out))
}

const STEP: f64 = 0.1;

fn share(v: &[f32], p: f64) -> f32 {
    let mut v: Vec<f32> = v.iter().copied().filter(|x| x.is_finite()).collect();
    v.sort_by(f32::total_cmp);
    v.get(((v.len().max(1) - 1) as f64 * p) as usize).copied().unwrap_or(0.0)
}

fn soft(v: &[f32], each: usize) -> Vec<f32> {
    let mut sum = vec![0.0f64];
    v.iter().for_each(|x| sum.push(sum[sum.len() - 1] + *x as f64));
    (0..v.len()).map(|i| {
        let (a, b) = (i.saturating_sub(each), (i + each + 1).min(v.len()));
        ((sum[b] - sum[a]) / (b - a) as f64) as f32
    }).collect()
}

pub struct Loudness {
    pub level: Vec<Vec<f32>>,
    pub apart: f32,
}

pub fn levels(heard: &[&Heard], lates: &[f64], long: f64) -> Loudness {
    let n = (long * PACE) as usize;
    let level: Vec<Vec<f32>> = heard.iter().zip(lates).map(|(h, l)| {
        let v: Vec<f32> = (0..n).map(|i| h.level.get((i as f64 + l * PACE).round().max(0.0) as usize).copied().unwrap_or(-100.0)).collect();
        let quiet: Vec<f32> = v.iter().map(|d| 10f32.powf(d / 10.0)).collect();
        let v: Vec<f32> = soft(&quiet, 12).iter().map(|p| 10.0 * p.max(1e-10).log10()).collect();
        let top = share(&v, 0.95);
        v.iter().map(|d| d - top).collect()
    }).collect();
    let apart = (1..level.len()).map(|k| {
        let d: Vec<f32> = (0..n).filter(|i| level[0][*i].max(level[k][*i]) > -14.0 && level[k][*i] > -75.0).map(|i| level[0][i] - level[k][i]).collect();
        share(&d, 0.9) - share(&d, 0.1)
    }).fold(0.0, f32::max);
    Loudness { level, apart }
}

fn path(sure: &[Vec<f32>], spoken: &[bool], turn: f32) -> Vec<usize> {
    let many = sure.len();
    let mut cost = vec![0.0f32; many];
    let mut from: Vec<Vec<usize>> = vec![];
    for (t, on) in spoken.iter().enumerate() {
        let top = (0..many).max_by(|a, b| cost[*a].total_cmp(&cost[*b])).unwrap_or(0);
        let was: Vec<usize> = (0..many).map(|i| if cost[top] - turn > cost[i] { top } else { i }).collect();
        cost = (0..many).map(|i| cost[was[i]] - if was[i] == i { 0.0 } else { turn } + if *on { sure[i][t] } else { 0.0 }).collect();
        from.push(was);
    }
    let mut now = (0..many).max_by(|a, b| cost[*a].total_cmp(&cost[*b])).unwrap_or(0);
    let mut out = vec![0; spoken.len()];
    for t in (0..spoken.len()).rev() {
        out[t] = now;
        now = from[t][now];
    }
    out
}

fn ahead(score: &[Vec<f32>], full: f32) -> Vec<Vec<f32>> {
    (0..score.len()).map(|i| (0..score[i].len()).map(|t| {
        let other = (0..score.len()).filter(|j| *j != i).map(|j| score[j][t]).fold(f32::MIN, f32::max);
        ((score[i][t] - other) / full).clamp(-1.0, 1.0)
    }).collect()).collect()
}

fn voices(shade: &[[f32; SHADES]], who: &[usize], sure: &[Vec<f32>], spoken: &[bool]) -> Vec<Vec<f32>> {
    let many = sure.len();
    let each = (STEP * PACE) as usize;
    let mut all: Vec<Option<[(f32, f32); SHADES]>> = vec![];
    for i in 0..many {
        let own: Vec<&[f32; SHADES]> = (0..who.len()).filter(|t| spoken[*t] && who[*t] == i && sure[i][*t] > 0.2).flat_map(|t| shade.get(t * each..((t + 1) * each).min(shade.len())).unwrap_or(&[])).collect();
        all.push((own.len() > 400).then(|| std::array::from_fn(|b| {
            let mean = own.iter().map(|s| s[b]).sum::<f32>() / own.len() as f32;
            (mean, (own.iter().map(|s| (s[b] - mean).powi(2)).sum::<f32>() / own.len() as f32).max(0.05))
        })));
    }
    if all.iter().flatten().count() < 2 {
        return vec![];
    }
    let like: Vec<Vec<f32>> = all.iter().map(|m| {
        let raw: Vec<f32> = (0..who.len()).map(|t| match m {
            Some(m) => {
                let part = shade.get(t * each..((t + 1) * each).min(shade.len())).unwrap_or(&[]);
                part.iter().map(|s| (0..SHADES).map(|b| -0.5 * (s[b] - m[b].0).powi(2) / m[b].1 - 0.5 * m[b].1.ln()).sum::<f32>()).sum::<f32>() / part.len().max(1) as f32
            }
            None => f32::NAN,
        }).collect();
        soft(&raw, 4)
    }).collect();
    (0..many).map(|i| (0..who.len()).map(|t| {
        let other = (0..many).filter(|j| *j != i && all[*j].is_some()).map(|j| like[j][t]).fold(f32::MIN, f32::max);
        if all[i].is_some() && other > f32::MIN { ((like[i][t] - other) / 2.0).clamp(-1.0, 1.0) } else { 0.0 }
    }).collect()).collect()
}

pub struct Told {
    pub who: Vec<usize>,
    pub sure: f64,
}

pub fn speaker(seen: &[Vec<f32>], shade: &[[f32; SHADES]], spoken: Vec<bool>) -> Told {
    let mut who = path(seen, &spoken, 10.0);
    for _ in 0..3 {
        let voice = voices(shade, &who, seen, &spoken);
        if voice.is_empty() {
            break;
        }
        let both: Vec<Vec<f32>> = seen.iter().zip(&voice).map(|(a, b)| a.iter().zip(b).map(|(a, b)| 0.6 * a + 0.6 * b).collect()).collect();
        who = path(&both, &spoken, 6.0);
    }
    let all = spoken.iter().filter(|s| **s).count().max(1);
    let good = (0..who.len()).filter(|t| spoken[*t] && seen[who[*t]][*t] > 0.0).count();
    Told { who, sure: good as f64 / all as f64 }
}

pub fn spoken(level: &[f32], words: &[trim::Word]) -> Vec<bool> {
    let each = (STEP * PACE) as usize;
    let many = level.len() / each;
    let mut out: Vec<bool> = (0..many).map(|t| words.is_empty() && level[t * each..(t + 1) * each].iter().copied().fold(f32::MIN, f32::max) > -22.0).collect();
    for w in words {
        (((w.1 / STEP) as usize)..=((w.2 / STEP) as usize)).for_each(|t| if let Some(o) = out.get_mut(t) { *o = true });
    }
    out
}

pub fn stepped(v: &[f32], late: f64, pace: f64, many: usize, wide: f64) -> Vec<f32> {
    let v = soft(v, (wide * pace / 2.0).round() as usize);
    (0..many).map(|t| ((t as f64 + 0.5) * STEP + late) * pace).map(|i| if i < 0.0 { 0.0 } else { v.get(i as usize).copied().unwrap_or(0.0) }).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub who: usize,
    pub from: f64,
    pub to: f64,
    pub first: usize,
    pub last: usize,
}

fn ends(w: &str) -> bool {
    w.trim_end_matches(['"', '”', '’', ')']).ends_with(['.', '?', '!', '…', '。', '？', '！'])
}

pub fn turns(told: &Told, words: &[trim::Word]) -> Vec<Turn> {
    let of = |w: &trim::Word| {
        let (a, b) = ((w.1 / STEP) as usize, (w.2 / STEP) as usize);
        let part = &told.who[a.min(told.who.len().max(1) - 1)..(b + 1).min(told.who.len())];
        part.get(part.len() / 2).copied().unwrap_or(0)
    };
    let mut by: Vec<usize> = words.iter().map(of).collect();
    for i in 1..by.len() {
        if by[i] == by[i - 1] {
            continue;
        }
        let near = (i.saturating_sub(3)..=(i + 3).min(by.len() - 1)).filter(|k| *k > 0 && (words[*k].1 - words[i].1).abs() < 1.5);
        let worth = |k: usize| f64::from(ends(&words[k - 1].0)) * 1.0 + (words[k].1 - words[k - 1].2).clamp(0.0, 1.0) - (words[k].1 - words[i].1).abs() * 0.5;
        if let Some(k) = near.max_by(|a, b| worth(*a).total_cmp(&worth(*b))) {
            let (old, new) = (by[i - 1], by[i]);
            if k < i && by[k..i].iter().all(|b| *b == old) {
                by[k..i].fill(new);
            } else if k > i && by[i..k].iter().all(|b| *b == new) {
                by[i..k].fill(old);
            }
        }
    }
    let mut out: Vec<Turn> = vec![];
    for (i, w) in words.iter().enumerate() {
        match out.last_mut().filter(|t| t.who == by[i]) {
            Some(t) => (t.to, t.last) = (w.2, i),
            None => out.push(Turn { who: by[i], from: w.1, to: w.2, first: i, last: i }),
        }
    }
    out
}

const SHORT: f64 = 1.3;
pub const LONG: f64 = 12.0;

pub fn cut(turns: &[Turn], words: &[trim::Word], wide: Option<usize>, calm: f64) -> Vec<Shown> {
    let mut held: Vec<Turn> = vec![];
    for t in turns {
        let brief = t.to - t.from < SHORT;
        match held.last_mut() {
            Some(h) if h.who == t.who || brief => (h.to, h.last) = (t.to, t.last),
            _ => held.push(t.clone()),
        }
    }
    let mut out: Vec<Shown> = vec![];
    let mut add = |cam: usize, at: f64| match out.last_mut() {
        Some(l) if l.cam == cam => {}
        Some(l) if at - l.at < 0.6 => l.cam = cam,
        _ => out.push(Shown { cam, at: (at * 100.0).round() / 100.0 }),
    };
    for (i, t) in held.iter().enumerate() {
        let before = i.checked_sub(1).map(|b| &held[b]);
        let from = before.map_or(0.0, |b| (t.from - 0.12).max((b.to + t.from) / 2.0));
        add(t.who, from);
        let listener = before.or(held.get(i + 1)).map(|b| b.who);
        let next = held.get(i + 1).map_or(t.to, |n| n.from);
        let mut seen = from;
        let mut turn = 0;
        for k in t.first..t.last {
            let (at, rest) = (words[k + 1].1 - 0.08, words[k + 1].1 - words[k].2);
            let pause = ends(&words[k].0) || words[k].0.ends_with([',', ';', ':']) || rest > 0.25;
            if at - seen < calm || !pause || next - at < 5.0 {
                continue;
            }
            let other = if turn % 2 == 0 { wide.or(listener) } else { listener.or(wide) };
            let Some(other) = other.filter(|o| *o != t.who) else { break };
            let most = if Some(other) == wide { 4.5 } else { 3.0 };
            let back = (k + 1..t.last).map(|j| words[j + 1].1 - 0.08).find(|b| b - at >= most * 0.6).unwrap_or(at + most).min(at + most);
            add(other, at);
            add(t.who, back);
            (seen, turn) = (back, turn + 1);
        }
    }
    out
}

fn part(h: &Heard, from: usize, to: usize) -> Heard {
    let (a, b) = (from.min(h.turn.len()), to.min(h.turn.len()));
    Heard { level: h.level[a..b].to_vec(), turn: h.turn[a..b].to_vec(), shade: vec![] }
}

pub fn lined(a: &Heard, b: &Heard) -> Option<(f64, f64)> {
    let n = a.turn.len();
    let third = n / 3;
    let early = (n > 12000).then(|| late(&part(a, 0, third), b)).flatten().map(|l| l.0);
    let end = (n > 12000).then(|| late(&part(a, n - third, n), b)).flatten().map(|l| l.0 - (n - third) as f64 / PACE);
    let long = n as f64 / PACE;
    if let (Some(x), Some(y)) = (early, end) {
        let rate = (y - x) / (long * 2.0 / 3.0);
        if rate.abs() < 0.0005 {
            let (first, last) = (x - rate * long / 6.0, y + rate * long / 6.0);
            return Some(if (last - first).abs() < 0.02 { ((x + y) / 2.0, (x + y) / 2.0) } else { (first, last) });
        }
    }
    late(a, b).map(|l| (l.0, l.0)).or(early.or(end).map(|l| (l, l)))
}

pub struct Mic {
    pub file: PathBuf,
    pub late: f64,
    pub gain: Vec<f32>,
}

pub fn mixed(mics: &[Mic], long: f64, out: &Path) -> Result<(), String> {
    const RATE: usize = 48000;
    let fail = |e: std::io::Error| format!("can't write {}: {e}", out.display());
    let total = (long * RATE as f64) as usize;
    let mut runs = vec![];
    for m in mics {
        let line = if m.late >= 0.0 { format!("atrim=start={:.4},asetpts=PTS-STARTPTS", m.late) } else { format!("adelay={:.1}:all=1", -m.late * 1000.0) };
        let mut run = Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", sound::MEDIA, "-i"]).arg(&m.file).args(["-map", "0:a:0", "-af", &format!("aresample={RATE}:async=1:first_pts=0,{line},apad"), "-t", &format!("{long:.3}"), "-ac", "1", "-f", "f32le", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "ffmpeg was not found")?;
        let from = run.stdout.take().ok_or("ffmpeg gave no sound")?;
        runs.push((run, from));
    }
    let mut file = std::io::BufWriter::new(std::fs::File::create(out).map_err(fail)?);
    let bytes = (total * 2) as u32;
    let mut head = b"RIFF".to_vec();
    head.extend((36 + bytes).to_le_bytes());
    head.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    head.extend((RATE as u32).to_le_bytes());
    head.extend((RATE as u32 * 2).to_le_bytes());
    head.extend(b"\x02\0\x10\0data");
    head.extend(bytes.to_le_bytes());
    file.write_all(&head).map_err(fail)?;
    let each = RATE / PACE as usize;
    let mut raw = vec![0u8; each * 4];
    for i in 0..total.div_ceil(each) {
        let mut sum = vec![0.0f32; each];
        for ((_, from), m) in runs.iter_mut().zip(mics) {
            raw.fill(0);
            let mut got = 0;
            while got < raw.len() {
                match from.read(&mut raw[got..]) {
                    Ok(n) if n > 0 => got += n,
                    _ => break,
                }
            }
            let g = |k: usize| m.gain.get(k).or(m.gain.last()).copied().unwrap_or(0.0);
            let (a, b) = (g(i), g(i + 1));
            for (k, (s, v)) in sum.iter_mut().zip(raw.as_chunks::<4>().0).enumerate() {
                *s += f32::from_le_bytes(*v) * (a + (b - a) * k as f32 / each as f32);
            }
        }
        let left = (total - i * each).min(each);
        let done: Vec<u8> = sum[..left].iter().flat_map(|v| ((v.clamp(-0.99, 0.99) * 32767.0) as i16).to_le_bytes()).collect();
        file.write_all(&done).map_err(fail)?;
    }
    for (mut run, from) in runs {
        drop(from);
        let _ = run.wait();
    }
    file.flush().map_err(fail)
}

pub fn gains(level: &[Vec<f32>], people: &[usize], told: &Told) -> Vec<Vec<f32>> {
    let each = (STEP * PACE) as usize;
    let n = level[people[0]].len();
    people.iter().enumerate().map(|(k, cam)| {
        let mut open: Vec<bool> = (0..n).map(|i| {
            let t = (i / each).min(told.who.len().max(1) - 1);
            let top = people.iter().map(|c| level[*c][i]).fold(f32::MIN, f32::max);
            told.who.get(t) == Some(&k) || level[*cam][i] > -16.0 && level[*cam][i] > top - 4.0
        }).collect();
        let mut held = 0;
        for i in (0..n).rev() {
            held = if open[i] { 6 } else { held.max(1) - 1 };
            open[i] |= held > 0;
        }
        let mut now = 0.12f32;
        open.iter().map(|o| {
            now += (if *o { 1.0 } else { 0.12 } - now) * if *o { 0.35 } else { 0.04 };
            now
        }).collect()
    }).collect()
}

pub struct Seen {
    pub late: Vec<(f64, f64)>,
    pub long: Vec<f64>,
    pub shape: Vec<(f64, f64)>,
    pub face: Vec<Option<face::Face>>,
    pub many: Vec<usize>,
    pub wide: Option<usize>,
    pub people: Vec<usize>,
    pub track: Option<PathBuf>,
    pub told: Told,
}

fn shown(f: &Path) -> String {
    f.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string())
}

pub fn look(files: &[PathBuf], track: &Path) -> Result<Seen, String> {
    let shape: Vec<(f64, f64)> = files.iter().map(|f| crate::clip::shape(f).ok_or(format!("{} has no picture. Each file must be a camera that filmed the same talk", f.display()))).collect::<Result<_, _>>()?;
    let long: Vec<f64> = files.iter().map(|f| sound::length(f)).collect::<Result<_, _>>()?;
    let all: Vec<Heard> = files.iter().map(|f| heard(f)).collect::<Result<_, _>>()?;
    let mut lates = vec![(0.0, 0.0)];
    for k in 1..files.len() {
        lates.push(lined(&all[0], &all[k]).ok_or(format!("{} does not hear the same talk as {}: no moment of the two sounds fits together clearly. Are they from the same talk, and does each have the sound of the room? If you know it, write it yourself: <video src=\"{}\" with=\"{} 1.24s\" show=\"…\"/>, 1.24s is the moment of the second that belongs to the start of the first", files[k].display(), files[0].display(), shown(&files[0]), shown(&files[k])))?);
    }
    let groups: Vec<Option<(face::Face, face::Face, usize)>> = files.iter().zip(&long).map(|(f, l)| face::group(f, 0.0, *l)).collect();
    let face: Vec<Option<face::Face>> = groups.iter().map(|g| g.map(|g| g.0)).collect();
    let many: Vec<usize> = groups.iter().map(|g| g.map_or(0, |g| g.2)).collect();
    let tallest = groups.iter().flatten().filter(|g| g.2 == 1).map(|g| g.0.h).fold(0.0, f64::max);
    let people: Vec<usize> = (0..files.len()).filter(|i| groups[*i].is_some_and(|g| g.2 == 1 && g.0.h > tallest * 0.45)).collect();
    let wide = (0..files.len()).filter(|i| !people.contains(i)).max_by_key(|i| many[*i]);
    if people.len() + usize::from(wide.is_some()) < 2 || people.is_empty() {
        return Err(format!("in none of the {} files one person was seen alone, so there is nobody to cut to. Each camera should show one speaker, one more may show all of them", files.len()));
    }
    let first: Vec<f64> = lates.iter().map(|l| (l.0 + l.1) / 2.0).collect();
    let heard: Vec<&Heard> = people.iter().map(|p| &all[*p]).collect();
    let own = levels(&heard, &people.iter().map(|p| first[*p]).collect::<Vec<_>>(), long[0]);
    let mics = people.len() > 1 && own.apart > 7.0;
    let top: Vec<f32> = (0..own.level[0].len()).map(|i| own.level.iter().map(|l| l[i]).fold(f32::MIN, f32::max)).collect();
    let on = spoken(&top, &[]);
    let mut lips = vec![];
    for p in &people {
        let m = mouth(&files[*p], shape[*p], long[*p])?.unwrap_or_default();
        lips.push(stepped(&m.iter().map(|m| m[0] - 0.5 * m[1]).collect::<Vec<_>>(), first[*p], LOOKS, on.len(), 1.0));
    }
    if people.len() == 1 {
        lips.push(vec![0.055; on.len()]);
    }
    let mut seen = ahead(&lips, 0.05);
    if mics {
        let loud: Vec<Vec<f32>> = own.level.iter().map(|l| stepped(l, 0.0, PACE, on.len(), 0.3)).collect();
        seen.iter_mut().zip(ahead(&loud, 6.0)).for_each(|(s, l)| s.iter_mut().zip(l).for_each(|(s, l)| *s = (*s * 0.4 + l).clamp(-1.0, 1.0)));
    }
    let shade = if mics { (0..all[people[0]].shade.len().min(own.level[0].len())).map(|_| [0.0; SHADES]).collect() } else { all[0].shade.clone() };
    let told = speaker(&seen, &shade, on);
    let track = if mics {
        let each: Vec<Vec<f32>> = gains(&own.level, &(0..people.len()).collect::<Vec<_>>(), &told);
        let peak = |h: &Heard| 10f32.powf((-20.0 - share(&h.level, 0.95)).clamp(-20.0, 30.0) / 20.0);
        let mics: Vec<Mic> = people.iter().zip(each).map(|(p, g)| { let k = peak(&all[*p]); Mic { file: files[*p].clone(), late: first[*p], gain: g.into_iter().map(|g| g * k).collect() } }).collect();
        mixed(&mics, long[0], track)?;
        Some(track.to_path_buf())
    } else {
        None
    };
    Ok(Seen { late: lates, long, shape, face, many, wide, people, track, told })
}

impl Seen {
    pub fn shots(&self, words: &[trim::Word], calm: f64) -> (Vec<Turn>, Vec<Shown>) {
        let mut turns = turns(&self.told, words);
        let cam = |who: usize| self.people.get(who).copied().or(self.wide).unwrap_or(0);
        turns.iter_mut().for_each(|t| t.who = cam(t.who));
        let shots = cut(&turns, words, self.wide, calm);
        let ends: Vec<f64> = shots.iter().skip(1).map(|s| s.at).chain([self.long[0]]).collect();
        let runs = |c: usize| (-self.late[c].0, self.long[c] - self.late[c].1);
        let shots = shots.into_iter().zip(ends).flat_map(|(s, to)| {
            let (begin, end) = runs(s.cam);
            if begin <= s.at + 0.001 && end >= to - 0.05 {
                return vec![s];
            }
            let spare = self.wide.filter(|w| runs(*w).0 <= s.at + 0.001 && runs(*w).1 >= to - 0.05).unwrap_or(0);
            let (from, till) = (begin.max(s.at), end.min(to));
            if till - from < 1.0 {
                return vec![Shown { cam: spare, ..s }];
            }
            let up = |t: f64| (t * 100.0).ceil() / 100.0;
            let mut all = vec![];
            if from > s.at + 0.001 {
                all.push(Shown { cam: spare, at: s.at });
            }
            all.push(Shown { cam: s.cam, at: if from > s.at + 0.001 { up(from) + 0.01 } else { s.at } });
            if till < to - 0.05 {
                all.push(Shown { cam: spare, at: up(till) - 0.05 });
            }
            all
        });
        let mut shots: Vec<Shown> = shots.collect();
        shots.dedup_by(|b, a| a.cam == b.cam);
        (turns, shots)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk(from: usize, n: usize, stretch: f64) -> Vec<f32> {
        let mut seed = 7u32;
        let raw: Vec<f32> = (0..8000 * 200).map(|i| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let mut beat = (i / 900) as u32 + 12345;
            for (a, b) in [(13, 17), (5, 11), (9, 7)] {
                beat ^= beat << a;
                beat ^= beat >> b;
                beat = beat.wrapping_mul(2246822519);
            }
            let on = (beat >> 13) % 5 > 1;
            ((seed >> 16) as f32 / 65536.0 - 0.5) * if on { 0.5 } else { 0.004 }
        }).collect();
        (0..n).map(|i| raw.get(from + (i as f64 * stretch) as usize).copied().unwrap_or(0.0)).collect()
    }

    #[test]
    fn cameras_are_lined_up_by_what_they_hear() {
        let first = of(&talk(0, 8000 * 60, 1.0));
        for (from, n) in [(8000 * 3 + 2960, 8000 * 40), (0, 8000 * 25), (8000 * 30, 8000 * 60)] {
            let quiet: Vec<f32> = talk(from, n, 1.0).iter().map(|v| v * 0.05).collect();
            let l = lined(&first, &of(&quiet)).unwrap();
            assert!((l.0 + from as f64 / 8000.0).abs() < 0.006 && l.0 == l.1, "{l:?} {from}");
        }
        let mut seed = 99u32;
        let other: Vec<f32> = (0..8000 * 60).map(|i| {
            seed = seed.wrapping_mul(22695477).wrapping_add(1);
            ((seed >> 16) as f32 / 65536.0 - 0.5) * if (i / 1130) % 3 > 0 { 0.4 } else { 0.01 }
        }).collect();
        assert!(lined(&first, &of(&other)).is_none());
    }

    #[test]
    fn a_clock_that_runs_away_is_evened_out() {
        let first = of(&talk(0, 8000 * 180, 1.0));
        let l = lined(&first, &of(&talk(0, 8000 * 179, 1.0002))).unwrap();
        assert!(l.0.abs() < 0.012 && (l.1 + 0.036).abs() < 0.012, "{l:?}");
    }

    fn words(text: &str) -> Vec<trim::Word> {
        let mut t = 0.0;
        text.split_whitespace().map(|w| {
            let a = t;
            t += if ends(w) { 0.8 } else { 0.4 };
            (w.to_string(), a, a + 0.35)
        }).collect()
    }

    fn told(words: &[trim::Word], who: impl Fn(usize) -> usize) -> Told {
        let long = (words[words.len() - 1].2 / STEP) as usize + 3;
        Told { who: (0..long).map(|t| who(words.iter().rposition(|w| w.1 <= t as f64 * STEP + 0.05).unwrap_or(0))).collect(), sure: 1.0 }
    }

    #[test]
    fn a_turn_begins_where_its_sentence_begins() {
        let w = words("Is it hard to make a lid? It is not hard at all. You press it and it stays. Good to know.");
        let t = turns(&told(&w, |i| usize::from((9..17).contains(&i))), &w);
        assert_eq!(t.iter().map(|t| (t.who, t.first)).collect::<Vec<_>>(), [(0, 0), (1, 7), (0, 19)]);
    }

    #[test]
    fn a_short_yes_gets_no_cut_and_a_long_turn_shows_the_listener() {
        let long = "We press the lid and we wait for a while. ".repeat(10);
        let w = words(&format!("So how is a lid made? {long}Yes. {long}Thank you for that long answer."));
        let yes = w.iter().position(|w| w.0 == "Yes.").unwrap();
        let end = w.iter().position(|w| w.0 == "Thank").unwrap();
        let t = turns(&told(&w, |i| usize::from(i >= 6 && i != yes && i < end)), &w);
        assert_eq!(t.len(), 5);
        let shots = cut(&t, &w, None, LONG);
        assert!(!shots.iter().any(|s| (s.at - w[yes].1).abs() < 0.3), "{shots:?}");
        assert!(shots.iter().any(|s| s.cam == 1 && s.at < w[6].1 && w[6].1 - s.at < 0.3), "{shots:?}");
        let looks: Vec<f64> = shots.windows(3).filter(|s| s[1].cam == 0 && s[0].cam == 1 && s[2].cam == 1).map(|s| s[2].at - s[1].at).collect();
        assert!(looks.len() >= 3 && looks.iter().all(|l| (1.0..=3.1).contains(l)), "{looks:?}");
        assert!(cut(&t, &w, Some(2), LONG).iter().any(|s| s.cam == 2));
    }
}
