use crate::draw::{Op, Paint, Shape2, fingerprint};
use crate::style::Color;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use vello_cpu::Pixmap;
use vello_cpu::kurbo::{Affine, Rect, Vec2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub off: Vec2,
    pub soft: f64,
    pub ink: Option<Color>,
    pub glow: bool,
    pub part: f32,
}

pub struct Soft {
    pub ops: Vec<Op>,
    pub area: Rect,
    soft: f64,
    own: bool,
    glow: bool,
    pub key: u64,
}

const FINE: f64 = 3.0;
const MOST: f64 = 1200.0;
const KEPT: usize = 32 << 20;
const LARGE: f64 = 2.0e6;

fn words(v: &str) -> Vec<String> {
    let (mut out, mut deep) = (vec![String::new()], 0);
    for c in v.chars() {
        deep += (c == '(') as i32 - (c == ')') as i32;
        if deep == 0 && (c.is_whitespace() || c == ',') {
            out.push(String::new());
        } else if let Some(w) = out.last_mut() {
            w.push(c);
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

pub fn read(v: &str, glow: bool, area: Rect) -> Result<Option<Cast>, String> {
    let name = if glow { "glow" } else { "shadow" };
    if v.trim() == "none" {
        return Ok(None);
    }
    let (mut n, mut ink): (Vec<f64>, Option<Color>) = (vec![], None);
    for w in words(v) {
        if let Ok(x) = w.trim_end_matches("px").parse::<f64>() {
            n.push(x);
        } else if ink.is_none() {
            ink = Some(crate::style::color(&w).map_err(|m| format!("{name}=\"{v}\": {m}"))?);
        } else {
            return Err(format!("{name}=\"{v}\" names two colours"));
        }
    }
    let size = (area.width().max(0.0) * area.height().max(0.0)).sqrt();
    let (off, blur) = match (n[..].to_vec().as_slice(), glow) {
        ([], false) => (Vec2::new(0.0, size * 0.05), size * 0.12),
        ([], true) => (Vec2::ZERO, size * 0.5),
        ([b], false) => (Vec2::new(0.0, b * 0.5), *b),
        ([b], true) => (Vec2::ZERO, *b),
        ([x, y, b], false) => (Vec2::new(*x, *y), *b),
        _ if glow => return Err(format!("glow=\"{v}\" takes one number, how far the light reaches, and a colour: glow=\"40 #ffb347\"")),
        _ => return Err(format!("shadow=\"{v}\" takes one number, how soft it is, or three, right, down and soft, and a colour: shadow=\"0 12 30 #0006\"")),
    };
    if !blur.is_finite() || blur < 0.0 {
        return Err(format!("{name}=\"{v}\": the size can't be below 0"));
    }
    let ink = if glow { ink } else { ink.or(Some(Color::new([0.0, 0.0, 0.0, 0.35]))) };
    Ok(Some(Cast { off, soft: blur / 2.0, ink, glow, part: 1.0 }).filter(|_| blur > 0.0 || !glow))
}

pub fn between(a: Option<Cast>, b: Option<Cast>, p: f64) -> Option<Cast> {
    match (a, b) {
        (None, None) => None,
        (Some(a), None) => Some(Cast { part: a.part * (1.0 - p) as f32, ..a }),
        (None, Some(b)) => Some(Cast { part: b.part * p as f32, ..b }),
        (Some(a), Some(b)) => Some(Cast {
            off: a.off + (b.off - a.off) * p,
            soft: a.soft + (b.soft - a.soft) * p,
            ink: match (a.ink, b.ink) {
                (Some(x), Some(y)) => Some(Color::new(std::array::from_fn(|i| x.components[i] + (y.components[i] - x.components[i]) * p as f32))),
                (x, y) => if p < 0.5 { x } else { y },
            },
            ..b
        }),
    }
}

pub fn size(m: &Affine) -> f64 {
    m.determinant().abs().sqrt()
}

pub fn moved(op: &Op, m: Affine) -> Op {
    let mut op = op.clone();
    match &mut op {
        Op::Clip(_, t) | Op::Blur(_, t) | Op::Glow(_, _, t) | Op::Blend(_, _, _, t) | Op::Frost(_, _, t) | Op::Look(_, _, t, _) | Op::Draw(_, _, t, _) => *t = m * *t,
        _ => {}
    }
    op
}

impl Cast {
    pub fn under(&self, ops: &[Op], home: Affine) -> Option<Op> {
        if size(&home) < 1e-6 || self.part <= 0.002 {
            return None;
        }
        let back = home.inverse();
        let near = |m: Affine| Affine::new(m.as_coeffs().map(|v| (v * 1e4).round() / 1e4));
        let most = ops.iter().filter_map(|o| if let Op::Draw(_, _, _, a) = o { Some(*a) } else { None }).fold(0.0, f32::max);
        if most <= 0.002 {
            return None;
        }
        let list: Vec<Op> = ops.iter().filter(|o| !matches!(o, Op::Draw(Shape2::Cast(_), ..))).map(|o| {
            let mut o = moved(o, back);
            match &mut o {
                Op::Draw(_, paint, t, a) => {
                    *t = near(*t);
                    *a = (*a / most * 256.0).round() / 256.0;
                    if let (Paint::Solid(c), true) = (paint, self.ink.is_some()) {
                        *c = Color::new([0.0, 0.0, 0.0, c.components[3]]);
                    }
                }
                Op::Clip(_, t) => *t = near(*t),
                _ => {}
            }
            o
        }).collect();
        let area = list.iter().filter_map(|o| if let Op::Draw(s, _, t, _) = o { Some(crate::over::bounds(s, t)) } else { None }).filter(|r| r.is_finite()).reduce(|a, b| a.union(b))?;
        let area = area.inflate(self.soft * 3.0 + 2.0, self.soft * 3.0 + 2.0);
        if !area.is_finite() {
            return None;
        }
        let key = fingerprint(&list) ^ (self.soft * 1024.0).round().to_bits().rotate_left(9) ^ self.glow as u64;
        let at = Affine::translate(self.off * size(&home)) * home;
        let soft = Soft { ops: list, area, soft: self.soft, own: self.ink.is_none(), glow: self.glow, key };
        Some(Op::Draw(Shape2::Cast(Arc::new(soft)), Paint::Solid(self.ink.unwrap_or(Color::WHITE)), at, most * self.part))
    }
}

type Key = (u64, u64, [u8; 4]);

struct Map {
    key: Key,
    map: Arc<Pixmap>,
}

static MAPS: Mutex<VecDeque<Map>> = Mutex::new(VecDeque::new());

fn known(key: Key) -> Option<Arc<Pixmap>> {
    let mut maps = MAPS.lock().ok()?;
    let i = maps.iter().position(|m| m.key == key)?;
    let m = maps.remove(i)?;
    let map = m.map.clone();
    maps.push_front(m);
    Some(map)
}

fn keep(key: Key, map: Arc<Pixmap>) {
    let Ok(mut maps) = MAPS.lock() else { return };
    maps.push_front(Map { key, map });
    let mut room = 0;
    maps.retain(|m| {
        room += m.map.width() as usize * m.map.height() as usize * 4;
        room <= KEPT
    });
}

fn widened(small: &Pixmap, w: u16, h: u16, k: f64) -> Pixmap {
    let (sw, sh, src) = (small.width() as usize, small.height() as usize, small.data_as_u8_slice());
    let taps = |n: u16, most: usize| -> Vec<(usize, usize, i32)> {
        (0..n).map(|i| {
            let v = ((i as f64 + 0.5) * k - 0.5).clamp(0.0, (most - 1) as f64);
            (v as usize, (v as usize + 1).min(most - 1), (v.fract() * 256.0) as i32)
        }).collect()
    };
    let (across, down) = (taps(w, sw), taps(h, sh));
    let mut out = Pixmap::new(w, h);
    let mut line = vec![0i32; sw * 4];
    for (row, (a, b, p)) in out.data_as_u8_slice_mut().chunks_exact_mut(w as usize * 4).zip(down) {
        let (top, low) = (&src[a * sw * 4..][..sw * 4], &src[b * sw * 4..][..sw * 4]);
        line.iter_mut().zip(top.iter().zip(low)).for_each(|(l, (x, y))| *l = *x as i32 * (256 - p) + *y as i32 * p);
        for (px, (a, b, p)) in row.chunks_exact_mut(4).zip(&across) {
            (0..4).for_each(|c| px[c] = ((line[a * 4 + c] * (256 - p) + line[b * 4 + c] * p + 32768) >> 16) as u8);
        }
    }
    out.recompute_may_have_transparency();
    out
}

fn blurred(px: &mut [[f32; 4]], w: usize, h: usize, dev: f64) {
    if dev < 0.2 {
        return;
    }
    let far = (dev * 3.0).ceil() as usize;
    let mut k: Vec<f32> = (0..=far).map(|i| (-((i * i) as f64) / (2.0 * dev * dev)).exp() as f32).collect();
    let sum = k[0] + k[1..].iter().sum::<f32>() * 2.0;
    k.iter_mut().for_each(|v| *v /= sum);
    let mut run = |from: &dyn Fn(usize) -> usize, n: usize, line: &mut Vec<[f32; 4]>| {
        line.clear();
        line.resize(far, [0.0; 4]);
        line.extend((0..n).map(|i| px[from(i)]));
        line.resize(n + far * 2, [0.0; 4]);
        for i in 0..n {
            let mid = i + far;
            let mut s = line[mid].map(|v| v * k[0]);
            for (d, k) in k.iter().enumerate().skip(1) {
                let (a, b) = (line[mid - d], line[mid + d]);
                (0..4).for_each(|c| s[c] += (a[c] + b[c]) * k);
            }
            px[from(i)] = s;
        }
    };
    let mut line = vec![];
    (0..h).for_each(|y| run(&|x| y * w + x, w, &mut line));
    (0..w).for_each(|x| run(&|y| y * w + x, h, &mut line));
}

impl Soft {
    fn scale(&self, by: f64) -> f64 {
        let want = if self.soft * by <= FINE { by } else { FINE / self.soft };
        want.min(MOST / self.area.width().max(self.area.height()).max(1.0))
    }

    pub fn lies(&self, t: &Affine, ink: Color) -> Option<(Arc<Pixmap>, Affine)> {
        let c = t.as_coeffs();
        let by = c[0];
        if by <= 0.0 || (c[3] - by).abs() > by * 1e-6 || c[1].abs() + c[2].abs() > by * 1e-6 || self.soft * by < 2.0 {
            return None;
        }
        let (w, h) = ((self.area.width() * by).ceil(), (self.area.height() * by).ceil());
        if w < 1.0 || h < 1.0 || w * h > LARGE {
            return None;
        }
        let place = Affine::translate((*t * self.area.origin()).to_vec2().round());
        let key = (self.key, (by * 1e6).round() as u64 | 1 << 63, if self.own { [0; 4] } else { ink.to_rgba8().to_u8_array() });
        if let Some(map) = known(key) {
            return Some((map, place));
        }
        let (small, _) = self.map(ink, by);
        let k = self.scale(by) / by;
        let map = Arc::new(widened(&small, w as u16, h as u16, k));
        keep(key, map.clone());
        Some((map, place))
    }

    pub fn map(&self, ink: Color, by: f64) -> (Arc<Pixmap>, Affine) {
        let k = self.scale(by);
        let (w, h) = ((self.area.width() * k).ceil().max(1.0) as u16, (self.area.height() * k).ceil().max(1.0) as u16);
        let at = Affine::translate(self.area.origin().to_vec2()) * Affine::scale(1.0 / k);
        let key = (self.key, (k * 1e6).round() as u64, if self.own { [0; 4] } else { ink.to_rgba8().to_u8_array() });
        if let Some(map) = known(key) {
            return (map, at);
        }
        let ops: Vec<Op> = self.ops.iter().map(|o| moved(o, at.inverse())).collect();
        let mut px: Vec<[f32; 4]> = crate::draw::small(&ops, w, h).chunks_exact(4).map(|p| std::array::from_fn(|i| p[i] as f32)).collect();
        blurred(&mut px, w as usize, h as usize, self.soft * k);
        let peak = px.iter().fold(0.0f32, |m, p| m.max(p[3]));
        let gain = if self.glow && peak > 0.5 { (230.0 / peak).clamp(1.0, 3.0) } else { 1.0 };
        let mut map = Pixmap::new(w, h);
        let tone = ink.components;
        for (to, p) in map.data_as_u8_slice_mut().chunks_exact_mut(4).zip(&px) {
            let v = if self.own { p.map(|v| v * gain) } else { std::array::from_fn(|i| p[3] * gain * tone[3] * if i < 3 { tone[i] } else { 1.0 }) };
            (0..4).for_each(|i| to[i] = v[i].round().clamp(0.0, 255.0) as u8);
        }
        map.recompute_may_have_transparency();
        let map = Arc::new(map);
        keep(key, map.clone());
        (map, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_is_read_from_one_or_three_numbers_and_a_colour() {
        let area = Rect::new(0.0, 0.0, 100.0, 100.0);
        let s = |v: &str| read(v, false, area).unwrap().unwrap();
        assert_eq!((s("30").off, s("30").soft), (Vec2::new(0.0, 15.0), 15.0));
        assert_eq!((s("4 8 20 rgba(0, 0, 0, 0.5)").off, s("4 8 20 rgba(0, 0, 0, 0.5)").ink.unwrap().components[3]), (Vec2::new(4.0, 8.0), 0.5));
        assert!(s("").soft > 0.0 && read("none", false, area).unwrap().is_none());
        assert!(read("1 2", false, area).is_err() && read("1 2 3", true, area).is_err() && read("blurry", true, area).is_err());
        let g = read("#ffb347 40", true, area).unwrap().unwrap();
        assert!(g.glow && g.soft == 20.0 && g.ink.is_some() && read("0 #ffb347", true, area).unwrap().is_none());
        assert!(read("40", true, area).unwrap().unwrap().ink.is_none());
    }

    #[test]
    fn a_blur_keeps_the_sum_of_what_it_spreads() {
        let mut px = vec![[0.0; 4]; 41 * 41];
        px[20 * 41 + 20] = [1000.0; 4];
        blurred(&mut px, 41, 41, 3.0);
        let sum: f32 = px.iter().map(|p| p[3]).sum();
        assert!((sum - 1000.0).abs() < 5.0 && px[20 * 41 + 20][3] < 30.0 && (px[20 * 41 + 14][3] - px[14 * 41 + 20][3]).abs() < 1e-3);
    }
}
