use fearless_simd::{Level, Simd, dispatch, i32x4, prelude::*, u8x16};

pub struct Planes<'a> {
    pub size: (usize, usize),
    pub light: (&'a [u8], usize),
    pub blue: (&'a [u8], usize),
    pub red: (&'a [u8], usize),
    pub step: usize,
    pub full: bool,
}

struct Lines {
    light: Vec<i32>,
    blue: Vec<i32>,
    red: Vec<i32>,
    veil: Vec<i32>,
    near: Vec<i32>,
    far: Vec<i32>,
}

#[inline(always)]
fn line<S: Simd>(s: S, from: (&[u8], usize), y: usize, step: usize, none: u8, out: &mut [i32]) {
    let row = from.0.get(y * from.1..).unwrap_or_default();
    let has = row.len().div_ceil(step).min(out.len());
    let (out, rest) = out.split_at_mut(has);
    rest.fill(none as i32);
    if step == 1 {
        let (many, tail) = out.as_chunks_mut::<16>();
        for (o, p) in many.iter_mut().zip(row.as_chunks::<16>().0) {
            let (a, b) = u8x16::simd_from(s, *p).widen();
            let ((a, b), (c, d)) = (a.widen(), b.widen());
            for (o, v) in o.as_chunks_mut::<4>().0.iter_mut().zip([a, b, c, d]) {
                v.bitcast::<i32x4<S>>().store_slice(o);
            }
        }
        tail.iter_mut().zip(&row[many.len() * 16..]).for_each(|(o, v)| *o = *v as i32);
    } else {
        out.iter_mut().zip(row.chunks(step)).for_each(|(o, v)| *o = v[0] as i32);
    }
}

#[inline(always)]
fn spread<S: Simd>(s: S, from: (&[u8], usize), step: usize, y: usize, h: usize, near: &mut [i32], far: &mut [i32], out: &mut [i32]) {
    let beyond = if y % 2 == 1 { (y / 2 + 1).min(h - 1) } else { (y / 2).saturating_sub(1) };
    line(s, from, y / 2, step, 128, near);
    line(s, from, beyond, step, 128, far);
    near.iter_mut().zip(far.iter()).for_each(|(n, f)| *n = *n * 3 + *f);
    let last = near.len() - 1;
    for ((pair, own), next) in out.as_chunks_mut::<2>().0.iter_mut().zip(near.iter()).zip(near[1..].iter().chain([&near[last]])) {
        *pair = [(own * 2 + 4) >> 3, (own + next + 4) >> 3];
    }
    if out.len() % 2 == 1 {
        out[last * 2] = (near[last] * 2 + 4) >> 3;
    }
}

fn level(full: bool, out: &mut [i32]) {
    if full {
        out.iter_mut().for_each(|v| *v = *v * 298 * 219 / 255);
    } else {
        out.iter_mut().for_each(|v| *v = (*v - 16) * 298);
    }
}

fn own(full: bool, out: &mut [i32]) {
    if full {
        out.iter_mut().for_each(|v| *v = (*v - 128) * 224 / 255);
    } else {
        out.iter_mut().for_each(|v| *v -= 128);
    }
}

#[inline(always)]
fn one<S: Simd>(v: i32x4<S>) -> i32x4<S> {
    ((v + 128) >> 8).max(0).min(255)
}

#[inline(always)]
fn all<S: Simd>(s: S, p: &Planes, veil: Option<&Planes>, w: usize, out: &mut [u8]) {
    let (new, ch) = (|n: usize| vec![0i32; n], p.size.1.div_ceil(2).max(1));
    let half = w.div_ceil(2);
    let mut l = Lines { light: new(w), blue: new(w), red: new(w), veil: vec![255; w], near: new(half), far: new(half) };
    for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
        line(s, p.light, y, 1, 16, &mut l.light);
        level(p.full, &mut l.light);
        spread(s, p.blue, p.step, y, ch, &mut l.near, &mut l.far, &mut l.blue);
        spread(s, p.red, p.step, y, ch, &mut l.near, &mut l.far, &mut l.red);
        own(p.full, &mut l.blue);
        own(p.full, &mut l.red);
        if let Some(q) = veil {
            line(s, q.light, y, 1, 16, &mut l.veil);
            level(q.full, &mut l.veil);
            l.veil.iter_mut().for_each(|a| *a = ((*a + 128) >> 8).clamp(0, 255));
        }
        for (i, o) in row.chunks_mut(16).enumerate() {
            let four = |v: &[i32]| i32x4::simd_from(s, v[i * 4..].first_chunk::<4>().copied().unwrap_or_else(|| std::array::from_fn(|k| v.get(i * 4 + k).copied().unwrap_or(0))));
            let (light, u, v, a) = (four(&l.light), four(&l.blue), four(&l.red), four(&l.veil));
            let (r, g, b) = (one(light + v * 459).min(a), one(light - u * 55 - v * 136).min(a), one(light + u * 541).min(a));
            let px: [i32; 4] = (r | g << 8 | b << 16 | a << 24).into();
            o.as_chunks_mut::<4>().0.iter_mut().zip(px).for_each(|(o, v)| *o = v.to_le_bytes());
        }
    }
}

pub fn tint(p: &Planes, veil: Option<&Planes>, w: usize, out: &mut [u8]) {
    dispatch!(Level::new(), s => all(s, p, veil, w, out));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_way_gives_the_colours_of_the_plain_formula_at_every_size() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut dice = |n: usize| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as usize % n
        };
        for n in 0..200 {
            let (w, h, full, step) = (1 + dice(70), 1 + dice(9), n % 5 == 0, 1 + n % 2);
            let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
            let (line, wide) = (w + dice(5), cw * step + dice(5));
            let mut noise = |n: usize| (0..n).map(|_| dice(256) as u8).collect::<Vec<u8>>();
            let (light, blue, red, veil) = (noise(line * h), noise(wide * ch), noise(wide * ch), noise(line * h));
            let p = Planes { size: (w, h), light: (&light, line), blue: (&blue, wide), red: (&red, wide), step, full };
            let q = Planes { size: (w, h), light: (&veil, line), blue: (&blue, wide), red: (&red, wide), step, full: false };
            let mut got = vec![0; w * h * 4];
            tint(&p, (n % 3 == 0).then_some(&q), w, &mut got);
            let soft = |from: &[u8], x: usize, y: usize| {
                let at = |x: usize, y: usize| from[y.min(ch - 1) * wide + x.min(cw - 1) * step] as i32;
                let (beside, beyond) = (if x % 2 == 1 { x / 2 + 1 } else { x / 2 }, if y % 2 == 1 { y / 2 + 1 } else { (y / 2).saturating_sub(1) });
                let v = (((at(x / 2, y / 2) + at(beside, y / 2)) * 3 + at(x / 2, beyond) + at(beside, beyond) + 4) >> 3) - 128;
                if full { v * 224 / 255 } else { v }
            };
            let one = |c: i32| ((c + 128) >> 8).clamp(0, 255);
            for (i, px) in got.chunks_exact(4).enumerate() {
                let (x, y) = (i % w, i / w);
                let l = light[y * line + x] as i32;
                let (l, u, v) = (if full { l * 298 * 219 / 255 } else { (l - 16) * 298 }, soft(&blue, x, y), soft(&red, x, y));
                let a = if n % 3 == 0 { one((veil[y * line + x] as i32 - 16) * 298) } else { 255 };
                assert_eq!(px, [l + 459 * v, l - 55 * u - 136 * v, l + 541 * u].map(|c| one(c).min(a) as u8).into_iter().chain([a as u8]).collect::<Vec<_>>(), "{n}: {x} {y} of {w} x {h}");
            }
        }
    }

    #[test]
    fn a_plane_that_is_too_short_reads_as_grey() {
        let p = Planes { size: (7, 5), light: (&[90; 9], 7), blue: (&[1, 2], 4), red: (&[], 4), step: 1, full: false };
        let mut out = vec![0; 7 * 5 * 4];
        tint(&p, None, 7, &mut out);
        assert_eq!(out[34 * 4..], [0, 0, 0, 255]);
    }
}
