use rayon::prelude::*;
use std::{collections::HashMap, sync::LazyLock};

pub const DATA: &[u8] = include_bytes!("../assets/stepout.onnx");
const SHAPES: [(usize, usize); 4] = [(384, 224), (320, 288), (288, 320), (224, 384)];
const AGAIN: usize = 30;
const HAZE: f32 = 0.06;

static NET: LazyLock<Result<Net, String>> = LazyLock::new(|| Net::read(DATA));

fn number(d: &mut &[u8]) -> Option<u64> {
    let mut v = 0;
    for shift in (0..64).step_by(7) {
        let (b, rest) = d.split_first()?;
        *d = rest;
        v |= ((b & 127) as u64) << shift;
        if *b < 128 {
            return Some(v);
        }
    }
    None
}

fn fields(mut d: &[u8]) -> Option<Vec<(u64, u64, &[u8])>> {
    let mut out = vec![];
    while !d.is_empty() {
        let key = number(&mut d)?;
        let long = match key & 7 {
            0 => {
                out.push((key >> 3, number(&mut d)?, &d[..0]));
                continue;
            }
            1 => 8,
            2 => usize::try_from(number(&mut d)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let (a, rest) = d.split_at_checked(long)?;
        d = rest;
        out.push((key >> 3, 0, a));
    }
    Some(out)
}

fn numbers(all: &[(u64, u64, &[u8])], field: u64) -> Option<Vec<usize>> {
    let mut out = vec![];
    for (_, v, d) in all.iter().filter(|f| f.0 == field) {
        let mut d = *d;
        if d.is_empty() {
            out.push(*v as usize);
        }
        while !d.is_empty() {
            out.push(number(&mut d)? as usize);
        }
    }
    Some(out)
}

fn half(v: u16) -> f32 {
    let (sign, e, m) = (if v >> 15 == 1 { -1.0 } else { 1.0 }, (v >> 10 & 31) as i32, (v & 1023) as f32 / 1024.0);
    sign * if e == 0 { m * 2f32.powi(-14) } else { (1.0 + m) * 2f32.powi(e - 15) }
}

#[derive(Clone)]
struct Known {
    dims: Vec<usize>,
    v: Vec<f32>,
}

fn known(d: &[u8]) -> Option<(String, Known)> {
    let all = fields(d)?;
    let kind = all.iter().find(|f| f.0 == 2)?.1;
    let raw = all.iter().find(|f| f.0 == 9).map(|f| f.2).unwrap_or_default();
    let v = match kind {
        1 => raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect(),
        3 => raw.iter().map(|b| *b as i8 as f32).collect(),
        7 => raw.as_chunks::<8>().0.iter().map(|b| i64::from_le_bytes(*b) as f32).collect(),
        10 => raw.as_chunks::<2>().0.iter().map(|b| half(u16::from_le_bytes(*b))).collect(),
        _ => return None,
    };
    let name = all.iter().find(|f| f.0 == 8).map(|f| String::from_utf8_lossy(f.2).into_owned()).unwrap_or_default();
    Some((name, Known { dims: numbers(&all, 1)?, v }))
}

enum Work {
    Mix { side: usize, stride: usize, weights: Vec<f32>, bias: Vec<f32> },
    Each { side: usize, stride: usize, weights: Vec<f32>, bias: Vec<f32> },
    Bend,
    Times,
    Plus,
    Less(Vec<f32>),
    Over(Vec<f32>),
    Mean,
    Grow,
    Beside,
    Unfold,
}

struct Step {
    work: Work,
    a: usize,
    b: usize,
    out: usize,
    deep: usize,
}

struct Net {
    steps: Vec<Step>,
    slots: usize,
}

#[derive(Clone, Default)]
struct Map {
    w: usize,
    h: usize,
    deep: usize,
    v: Vec<f32>,
}

impl Net {
    fn read(d: &[u8]) -> Result<Net, String> {
        let broken = || "the built-in model can't be read".to_string();
        let top = fields(d).ok_or_else(broken)?;
        let graph = fields(top.iter().find(|f| f.0 == 7).ok_or_else(broken)?.2).ok_or_else(broken)?;
        let mut fixed: HashMap<String, Known> = HashMap::new();
        for f in graph.iter().filter(|f| f.0 == 5) {
            let (name, k) = known(f.2).ok_or_else(broken)?;
            fixed.insert(name, k);
        }
        let mut place: HashMap<String, usize> = HashMap::from([("picture".into(), 0)]);
        let mut deep = vec![3];
        let mut sizes: HashMap<String, usize> = HashMap::new();
        let mut steps = vec![];
        for f in graph.iter().filter(|f| f.0 == 1) {
            let node = fields(f.2).ok_or_else(broken)?;
            let texts = |n: u64| node.iter().filter(|f| f.0 == n).map(|f| String::from_utf8_lossy(f.2).into_owned()).collect::<Vec<_>>();
            let (from, to, kind) = (texts(1), texts(2).pop().ok_or_else(broken)?, texts(4).pop().ok_or_else(broken)?);
            let own: HashMap<String, Vec<(u64, u64, &[u8])>> = node.iter().filter(|f| f.0 == 5).filter_map(|f| {
                let all = fields(f.2)?;
                Some((String::from_utf8_lossy(all.iter().find(|f| f.0 == 1)?.2).into_owned(), all))
            }).collect();
            let list = |name: &str| own.get(name).and_then(|a| numbers(a, 8)).unwrap_or_default();
            let first = |i: usize| from.get(i).and_then(|n| fixed.get(n)).cloned();
            match kind.as_str() {
                "Constant" => {
                    let t = own.get("value").and_then(|a| a.iter().find(|f| f.0 == 5)).and_then(|f| known(f.2)).ok_or_else(broken)?;
                    fixed.insert(to, t.1);
                    continue;
                }
                "Cast" if first(0).is_some() => {
                    fixed.insert(to, first(0).ok_or_else(broken)?);
                    continue;
                }
                "DequantizeLinear" => {
                    let (mut k, by) = (first(0).ok_or_else(broken)?, first(1).ok_or_else(broken)?);
                    if first(2).is_some_and(|z| z.v.iter().any(|v| *v != 0.0)) || by.v.len() != k.dims[0] {
                        return Err(broken());
                    }
                    let each = k.v.len() / by.v.len();
                    k.v.chunks_exact_mut(each).zip(&by.v).for_each(|(r, s)| r.iter_mut().for_each(|v| *v *= s));
                    fixed.insert(to, k);
                    continue;
                }
                "Shape" => {
                    sizes.insert(to, *from.first().and_then(|n| place.get(n)).ok_or_else(broken)?);
                    continue;
                }
                "Gather" | "Unsqueeze" | "Slice" | "Cast" | "Concat" if from.first().is_some_and(|n| sizes.contains_key(n)) => {
                    let of = from.iter().rev().find_map(|n| sizes.get(n)).copied().ok_or_else(broken)?;
                    sizes.insert(to, of);
                    continue;
                }
                _ => {}
            }
            let a = *from.first().and_then(|n| place.get(n)).ok_or_else(broken)?;
            let b = if kind == "Resize" { from.get(3).and_then(|n| sizes.get(n)) } else { from.get(1).and_then(|n| place.get(n)) }.copied();
            let (work, many) = match (kind.as_str(), first(1), b) {
                ("Conv", Some(k), _) => {
                    let bias = first(2).ok_or_else(broken)?.v;
                    let [n, before, side, other] = k.dims[..] else { return Err(broken()) };
                    let stride = *list("strides").first().unwrap_or(&1);
                    if side != other || list("pads").iter().any(|p| *p != side / 2) || list("dilations").iter().any(|p| *p != 1) || bias.len() != n {
                        return Err(broken());
                    }
                    let alone = own.get("group").and_then(|g| g.iter().find(|f| f.0 == 3)).is_some_and(|f| f.1 > 1);
                    if alone && (before != 1 || n != deep[a]) || !alone && before != deep[a] {
                        return Err(broken());
                    }
                    let mut weights = vec![0.0; k.v.len()];
                    for (i, v) in k.v.iter().enumerate() {
                        let (o, c, at) = (i / (before * side * side), i / (side * side) % before, i % (side * side));
                        weights[(at * before + c) * n + o] = *v;
                    }
                    (if alone { Work::Each { side, stride, weights, bias } } else { Work::Mix { side, stride, weights, bias } }, n)
                }
                ("Sigmoid", ..) => (Work::Bend, deep[a]),
                ("Mul", _, Some(_)) => (Work::Times, deep[a]),
                ("Add", _, Some(_)) => (Work::Plus, deep[a]),
                ("Sub", Some(k), _) if [1, deep[a]].contains(&k.v.len()) => (Work::Less(k.v.iter().copied().cycle().take(deep[a]).collect()), deep[a]),
                ("Div", Some(k), _) if [1, deep[a]].contains(&k.v.len()) => (Work::Over(k.v.iter().copied().cycle().take(deep[a]).collect()), deep[a]),
                ("GlobalAveragePool", ..) => (Work::Mean, deep[a]),
                ("Resize", _, Some(_)) => (Work::Grow, deep[a]),
                ("Concat", _, Some(b)) if from.len() == 2 => (Work::Beside, deep[a] + deep[b]),
                ("DepthToSpace", ..) if deep[a] == 4 => (Work::Unfold, 1),
                _ => return Err(format!("the built-in model uses {kind}, which is not known here")),
            };
            place.insert(to, deep.len());
            steps.push(Step { work, a, b: b.unwrap_or(0), out: deep.len(), deep: many });
            deep.push(many);
        }
        if place.get("mask") != Some(&(deep.len() - 1)) {
            return Err(broken());
        }
        Ok(Net { steps, slots: deep.len() })
    }

    fn run(&self, picture: &[u8], (w, h): (usize, usize)) -> Vec<f32> {
        let mut last = vec![0; self.slots];
        for (i, s) in self.steps.iter().enumerate() {
            (last[s.a], last[s.b]) = (i, i);
        }
        let mut all = vec![Map::default(); self.slots];
        all[0] = Map { w, h, deep: 3, v: picture.iter().map(|v| *v as f32 / 255.0).collect() };
        for (i, s) in self.steps.iter().enumerate() {
            all[s.out] = s.work(&all[s.a], &all[s.b]);
            for k in [s.a, s.b] {
                if last[k] == i {
                    all[k] = Map::default();
                }
            }
        }
        std::mem::take(&mut all[self.slots - 1].v)
    }
}

fn bent(v: f32) -> f32 {
    let x = (-v).clamp(-80.0, 80.0) * std::f32::consts::LOG2_E;
    let whole = x.floor();
    let p = (x - whole) * std::f32::consts::LN_2;
    let part = 1.0 + p * (1.0 + p * (0.5 + p * (1.0 / 6.0 + p * (1.0 / 24.0 + p * (1.0 / 120.0 + p / 720.0)))));
    1.0 / (1.0 + part * f32::from_bits(((whole as i32 + 127) as u32) << 23))
}

impl Step {
    fn work(&self, a: &Map, b: &Map) -> Map {
        let n = self.deep;
        let same = |v: Vec<f32>| Map { w: a.w, h: a.h, deep: n, v };
        let fresh = |w: usize, h: usize| Map { w, h, deep: n, v: vec![0.0; w * h * n] };
        match &self.work {
            Work::Mix { side, stride, weights, bias } => {
                let mut out = fresh(a.w.div_ceil(*stride), a.h.div_ceil(*stride));
                let wide = out.w;
                out.v.par_chunks_mut(wide * n).enumerate().for_each(|(y, row)| mix(a, row, y * stride, (*side, *stride, n), weights, bias));
                out
            }
            Work::Each { side, stride, weights, bias } => {
                let mut out = fresh(a.w.div_ceil(*stride), a.h.div_ceil(*stride));
                let wide = out.w;
                out.v.par_chunks_mut(wide * n).enumerate().for_each(|(y, row)| each(a, row, y * stride, (*side, *stride, n), weights, bias));
                out
            }
            Work::Bend => same(a.v.iter().map(|v| bent(*v)).collect()),
            Work::Times if b.w * b.h == 1 => same(a.v.chunks_exact(n).flat_map(|p| p.iter().zip(&b.v).map(|(a, b)| a * b)).collect()),
            Work::Times => same(a.v.iter().zip(&b.v).map(|(a, b)| a * b).collect()),
            Work::Plus => same(a.v.iter().zip(&b.v).map(|(a, b)| a + b).collect()),
            Work::Less(k) => same(a.v.chunks_exact(n).flat_map(|p| p.iter().zip(k).map(|(a, b)| a - b)).collect()),
            Work::Over(k) => same(a.v.chunks_exact(n).flat_map(|p| p.iter().zip(k).map(|(a, b)| a / b)).collect()),
            Work::Mean => {
                let mut out = fresh(1, 1);
                a.v.chunks_exact(n).for_each(|p| out.v.iter_mut().zip(p).for_each(|(o, v)| *o += v));
                out.v.iter_mut().for_each(|v| *v /= (a.w * a.h) as f32);
                out
            }
            Work::Grow => {
                let mut out = fresh(b.w, b.h);
                let spot = |i: usize, to: usize, most: usize| {
                    let v = ((i as f32 + 0.5) * most as f32 / to as f32 - 0.5).clamp(0.0, (most - 1) as f32);
                    (v as usize, (v as usize + 1).min(most - 1), v.fract())
                };
                let wide = out.w;
                out.v.par_chunks_mut(wide * n).enumerate().for_each(|(y, row)| {
                    let (y0, y1, fy) = spot(y, b.h, a.h);
                    for (x, o) in row.chunks_exact_mut(n).enumerate() {
                        let (x0, x1, fx) = spot(x, b.w, a.w);
                        for (x, y, k) in [(x0, y0, (1.0 - fx) * (1.0 - fy)), (x1, y0, fx * (1.0 - fy)), (x0, y1, (1.0 - fx) * fy), (x1, y1, fx * fy)] {
                            o.iter_mut().zip(&a.v[(y * a.w + x) * n..][..n]).for_each(|(o, v)| *o += v * k);
                        }
                    }
                });
                out
            }
            Work::Beside => same(a.v.chunks_exact(a.deep).zip(b.v.chunks_exact(b.deep)).flat_map(|(a, b)| a.iter().chain(b).copied()).collect()),
            Work::Unfold => {
                let mut out = fresh(a.w * 2, a.h * 2);
                let wide = out.w;
                out.v.iter_mut().enumerate().for_each(|(i, o)| {
                    let (x, y) = (i % wide, i / wide);
                    *o = a.v[(y / 2 * a.w + x / 2) * 4 + y % 2 * 2 + x % 2];
                });
                out
            }
        }
    }
}

fn mix(a: &Map, row: &mut [f32], y: usize, (side, stride, n): (usize, usize, usize), weights: &[f32], bias: &[f32]) {
    let (before, pad) = (a.deep, side / 2);
    for (x, o) in row.chunks_exact_mut(n).enumerate() {
        o.copy_from_slice(bias);
        for k in 0..side * side {
            let (px, py) = (x * stride + k % side, y + k / side);
            if px < pad || py < pad || px - pad >= a.w || py - pad >= a.h {
                continue;
            }
            let at = ((py - pad) * a.w + px - pad) * before;
            let weights = &weights[k * before * n..(k + 1) * before * n];
            for (v, w) in a.v[at..at + before].chunks_exact(4).zip(weights.chunks_exact(4 * n)) {
                let ((w0, w1), (w2, w3)) = (w[..2 * n].split_at(n), w[2 * n..].split_at(n));
                for ((((o, p), q), r), s) in o.iter_mut().zip(w0).zip(w1).zip(w2).zip(w3) {
                    *o += v[0] * p + v[1] * q + v[2] * r + v[3] * s;
                }
            }
            for c in before / 4 * 4..before {
                o.iter_mut().zip(&weights[c * n..]).for_each(|(o, w)| *o += a.v[at + c] * w);
            }
        }
    }
}

fn each(a: &Map, row: &mut [f32], y: usize, (side, stride, n): (usize, usize, usize), weights: &[f32], bias: &[f32]) {
    let pad = side / 2;
    for (x, o) in row.chunks_exact_mut(n).enumerate() {
        o.copy_from_slice(bias);
        for (k, w) in weights.chunks_exact(n).enumerate() {
            let (px, py) = (x * stride + k % side, y + k / side);
            if px < pad || py < pad || px - pad >= a.w || py - pad >= a.h {
                continue;
            }
            let at = ((py - pad) * a.w + px - pad) * n;
            o.iter_mut().zip(&a.v[at..at + n]).zip(w).for_each(|((o, v), w)| *o += v * w);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    form: (usize, usize),
}

fn around(mask: &[f32], (mw, mh): (usize, usize), from: Area, (w, h): (usize, usize), old: Option<Area>) -> Option<Area> {
    let mut open: Vec<bool> = mask.iter().map(|v| *v > 0.35).collect();
    let mut all: Option<[usize; 4]> = None;
    for i in 0..open.len() {
        if !open[i] {
            continue;
        }
        open[i] = false;
        let (mut next, mut n, mut b) = (vec![i], 0, [mw, mh, 0, 0]);
        while let Some(k) = next.pop() {
            let (x, y) = (k % mw, k / mw);
            n += 1;
            b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
            for y in y.saturating_sub(1)..(y + 2).min(mh) {
                for x in x.saturating_sub(1)..(x + 2).min(mw) {
                    if std::mem::take(&mut open[y * mw + x]) {
                        next.push(y * mw + x);
                    }
                }
            }
        }
        if n as f64 > 0.004 * mask.len() as f64 {
            all = Some(all.map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]));
        }
    }
    let b = all?;
    let (sx, sy) = (from.w as f64 / mw as f64, from.h as f64 / mh as f64);
    let (a, t, c, d) = (from.x as f64 + b[0] as f64 * sx, from.y as f64 + b[1] as f64 * sy, from.x as f64 + b[2] as f64 * sx, from.y as f64 + b[3] as f64 * sy);
    let (bw, bh, fw, fh) = (c - a, d - t, w as f64, h as f64);
    if let Some(o) = old {
        let [x, y, ow, oh] = [o.x, o.y, o.w, o.h].map(|v| v as f64);
        let inside = (o.x == 0 || a - x > 0.05 * bw) && (o.y == 0 || t - y > 0.04 * bh) && (o.x + o.w >= w || x + ow - c > 0.05 * bw);
        if inside && (bw * 1.28 / ow).max(bh * 1.19 / oh) > 0.8 {
            return old;
        }
    }
    let (a, c) = ((a - 0.14 * bw).max(0.0), (c + 0.14 * bw).min(fw));
    let (t, d) = ((t - 0.14 * bh).max(0.0), (d + 0.05 * bh).min(fh));
    let (k, form) = SHAPES.iter().map(|s| (((c - a) / s.0 as f64).max((d - t) / s.1 as f64), *s)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))?;
    let (cw, ch) = (((k * form.0 as f64).round() as usize).clamp(1, w), ((k * form.1 as f64).round() as usize).clamp(1, h));
    let start = |v: f64, long: usize, most: usize| (v - long as f64 / 2.0).clamp(0.0, (most - long) as f64) as usize;
    Some(Area { x: start((a + c) / 2.0, cw, w), y: start((t + d) / 2.0, ch, h), w: cw, h: ch, form })
}

fn joined(mask: &mut [f32], w: usize) {
    let h = mask.len() / w;
    let mut kept = vec![false; mask.len()];
    let mut seen = kept.clone();
    for i in 0..mask.len() {
        if seen[i] || mask[i] < 0.6 {
            continue;
        }
        let (mut next, mut body, mut sure) = (vec![i], vec![], 0);
        seen[i] = true;
        while let Some(k) = next.pop() {
            body.push(k);
            sure += (mask[k] > 0.6) as usize;
            let (x, y) = (k % w, k / w);
            for y in y.saturating_sub(1)..(y + 2).min(h) {
                for x in x.saturating_sub(1)..(x + 2).min(w) {
                    let k = y * w + x;
                    if mask[k] > HAZE && !std::mem::replace(&mut seen[k], true) {
                        next.push(k);
                    }
                }
            }
        }
        if sure * 250 > mask.len() {
            body.iter().for_each(|k| kept[*k] = true);
        }
    }
    mask.iter_mut().zip(&kept).filter(|(_, k)| !**k).for_each(|(v, _)| *v = 0.0);
}

fn part(px: &[u8], w: usize, a: Area) -> Vec<u8> {
    let cut: Vec<u8> = (a.y..a.y + a.h).flat_map(|y| &px[(y * w + a.x) * 3..][..a.w * 3]).copied().collect();
    crate::cutout::scaled(&cut, 3, (a.w, a.h), a.form)
}

fn cubic(from: usize, start: f64, long: f64, to: usize, whole: usize) -> Vec<Option<(isize, [f32; 4])>> {
    (0..to).map(|i| {
        let at = (i as f64 + 0.5) * whole as f64 / to as f64 - start;
        if at < 0.0 || at >= long {
            return None;
        }
        let at = at * from as f64 / long - 0.5;
        let (first, t) = (at.floor(), (at - at.floor()) as f32);
        let far = |x: f32| -0.75 * x * x * x + 3.75 * x * x - 6.0 * x + 3.0;
        let near = |x: f32| (1.25 * x - 2.25) * x * x + 1.0;
        Some((first as isize - 1, [far(1.0 + t), near(t), near(1.0 - t), far(2.0 - t)]))
    }).collect()
}

fn spread(near: &[f32], a: Area, (w, h): (usize, usize), (tw, th): (usize, usize)) -> Vec<u8> {
    let (nw, nh) = a.form;
    let across = cubic(nw, a.x as f64, a.w as f64, tw, w);
    let down = cubic(nh, a.y as f64, a.h as f64, th, h);
    let mut out = vec![0u8; tw * th];
    out.par_chunks_mut(tw).zip(&down).for_each(|(row, d)| {
        let Some((y0, ys)) = d else { return };
        let mut mixed = vec![0f32; nw];
        for (j, k) in ys.iter().enumerate() {
            let y = (y0 + j as isize).clamp(0, nh as isize - 1) as usize;
            mixed.iter_mut().zip(&near[y * nw..]).for_each(|(m, v)| *m += v * k);
        }
        for (o, c) in row.iter_mut().zip(&across) {
            let Some((x0, xs)) = c else { continue };
            let v: f32 = xs.iter().enumerate().map(|(i, k)| mixed[(x0 + i as isize).clamp(0, nw as isize - 1) as usize] * k).sum();
            *o = (((v - HAZE) / (1.0 - 2.0 * HAZE)).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    });
    out
}

pub struct Eye {
    net: &'static Net,
    at: Option<Area>,
    count: usize,
}

impl Eye {
    pub fn open() -> Result<Eye, String> {
        Ok(Eye { net: NET.as_ref().map_err(String::clone)?, at: None, count: 0 })
    }

    pub fn cut(&mut self, px: &[u8], full: (usize, usize), size: (usize, usize)) -> Vec<u8> {
        let (w, h) = full;
        if self.at.is_none() || self.count.is_multiple_of(AGAIN) {
            let all = Area { x: 0, y: 0, w, h, form: if w >= h { SHAPES[0] } else { SHAPES[3] } };
            let new = around(&self.net.run(&part(px, w, all), all.form), all.form, all, full, self.at);
            self.at = match (self.at, new) {
                (Some(o), Some(n)) => {
                    let room = 0.05 * w as f64;
                    let out = (n.x as f64) < o.x as f64 - room || (n.x + n.w) as f64 > (o.x + o.w) as f64 + room;
                    Some(if out || ((n.w * n.h) as f64) < 0.6 * (o.w * o.h) as f64 { n } else { o })
                }
                _ => new,
            };
        }
        self.count += 1;
        let Some(a) = self.at else { return vec![0; size.0 * size.1] };
        let mut near = self.net.run(&part(px, w, a), a.form);
        self.at = around(&near, a.form, a, full, self.at);
        joined(&mut near, a.form.0);
        spread(&near, a, full, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn the_model_is_the_published_file_and_gives_its_numbers() {
        let sum: String = Sha256::digest(DATA).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(sum, "8e982bd3ea9edce4316ad55f12e30982a7ebd4628b33c02ef8ee4e026147a322");
        let (w, h) = (224usize, 384usize);
        let px: Vec<u8> = (0..w * h).map(|i| (i % w, i / w)).flat_map(|(x, y)| {
            let inside = x.abs_diff(112).pow(2) + y.abs_diff(120).pow(2) < 2500;
            [((x * 7 + y * 3) % 256) as u8, if inside { 210 } else { (x * y / 16 % 256) as u8 }, ((y * 5 + x * x / 9) % 256) as u8]
        }).collect();
        let mask = NET.as_ref().unwrap().run(&px, (w, h));
        for (x, y, want) in [(3, 3, 0.4102), (60, 100, 0.9913), (100, 120, 0.9858), (112, 120, 0.9969), (150, 140, 0.9992), (112, 200, 0.9983), (80, 300, 0.998), (200, 380, 0.9958)] {
            let got = mask[y * w + x];
            assert!((got - want).abs() < 0.002, "{x} {y}: {got}, onnxruntime says {want}");
        }
        assert!((mask.iter().sum::<f32>() / mask.len() as f32 - 0.8803).abs() < 0.001);
    }

    #[test]
    fn a_broken_or_strange_model_is_an_error() {
        assert!(Net::read(&DATA[..1000]).is_err() && Net::read(b"").is_err());
        let mut strange = DATA.to_vec();
        let at = strange.windows(12).position(|w| w == b"DepthToSpace").unwrap();
        strange[at..at + 12].copy_from_slice(b"DepthToSpice");
        assert!(Net::read(&strange).err().unwrap().contains("uses DepthToSpice"));
    }

    #[test]
    fn the_look_goes_where_the_person_is_and_stays_there() {
        let full = (1280, 720);
        let all = Area { x: 0, y: 0, w: 1280, h: 720, form: (384, 224) };
        let of = |x: std::ops::Range<usize>, y: std::ops::Range<usize>| (0..384 * 224).map(|i| if x.contains(&(i % 384)) && y.contains(&(i / 384)) { 1.0 } else { 0.0 }).collect::<Vec<f32>>();
        let a = around(&of(120..200, 60..224), (384, 224), all, full, None).unwrap();
        assert!(a.x < 400 && a.x + a.w > 667 && a.y < 193 && a.y + a.h == 720, "{a:?}");
        assert!(a.w < 800, "{a:?}");
        assert!(around(&of(0..3, 0..3), (384, 224), all, full, None).is_none());
        assert_eq!(around(&of(121..201, 61..224), (384, 224), all, full, Some(a)), Some(a));
    }

    #[test]
    fn what_hangs_on_nobody_goes_and_hair_stays() {
        let (w, h) = (100, 100);
        let mut mask = vec![0.0; w * h];
        for (x, y) in (0..w * h).map(|i| (i % w, i / w)) {
            mask[y * w + x] = match (x, y) {
                (20..50, 30..100) => 1.0,
                (50..60, 40..50) => 0.2,
                (80..86, 10..20) => 0.3,
                (90..94, 60..64) => 1.0,
                _ => 0.0,
            };
        }
        joined(&mut mask, w);
        assert_eq!([(30, 50), (55, 45), (82, 15), (92, 62)].map(|(x, y): (usize, usize)| mask[y * w + x]), [1.0, 0.2, 0.0, 0.0]);
    }

    #[test]
    fn a_mask_lands_where_it_was_looked_at() {
        let a = Area { x: 320, y: 0, w: 640, h: 720, form: (288, 320) };
        let out = spread(&vec![1.0; 288 * 320], a, (1280, 720), (1280, 768));
        assert!(out.iter().enumerate().all(|(i, v)| *v == if (320..960).contains(&(i % 1280)) { 255 } else { 0 }));
        let mut near = vec![0.0; 288 * 320];
        near[160 * 288 + 144] = 1.0;
        let out = spread(&near, a, (1280, 720), (1280, 768));
        let i = (0..out.len()).max_by_key(|i| out[*i]).unwrap();
        assert!((i % 1280).abs_diff(641) < 3 && (i / 1280).abs_diff(385) < 3, "{} {}", i % 1280, i / 1280);
    }
}
