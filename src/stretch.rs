use fearless_simd::{Level, Simd, dispatch, f32x4, i32x4, prelude::*, u8x16, u32x4};

type Taps = ([usize; 4], [f32; 4]);
type Dot = [f32; 4];

fn pull(from: f64, scale: f64, size: usize, a: u16, b: u16) -> Vec<Taps> {
    (a..b)
        .map(|i| {
            let p = ((i as f64 + 0.5 - from) / scale) as f32 + 0.5;
            let base = p.floor();
            let f = p - base;
            let at = [-2.0f32, -1.0, 0.0, 1.0].map(|k| (base + k).clamp(0.0, size as f32 - 1.0) as usize);
            let (s, t) = (1.0 / 18.0, 1.0 / 3.0);
            let w = [
                s + f * (-0.5 + f * (0.5 + t - f * 7.0 / 18.0)),
                16.0 / 18.0 + f * f * (-2.0 + f * 7.0 / 6.0),
                s + f * (0.5 + f * (1.5 - f * 7.0 / 6.0)),
                f * f * (-t + f * 7.0 / 18.0),
            ];
            (at, w)
        })
        .collect()
}

#[inline(always)]
fn read<S: Simd>(s: S, from: &[u8], out: &mut [Dot]) {
    let (four, rest) = from.as_chunks::<16>();
    let (many, tail) = out.as_chunks_mut::<4>();
    for (o, p) in many.iter_mut().zip(four) {
        let (a, b) = u8x16::simd_from(s, *p).widen();
        let ((a, b), (c, d)) = (a.widen(), b.widen());
        for (o, v) in o.iter_mut().zip([a, b, c, d]) {
            v.to_float::<f32x4<S>>().store_slice(o);
        }
    }
    let last = if many.len() < four.len() { &from[many.len() * 16..] } else { rest };
    for (o, p) in tail.iter_mut().zip(last.as_chunks::<4>().0) {
        *o = p.map(f32::from);
    }
}

#[inline(always)]
fn mix<S: Simd>(s: S, d: [&Dot; 4], k: &[f32x4<S>; 4]) -> f32x4<S> {
    let [a, b, c, d] = d.map(|v| f32x4::simd_from(s, *v));
    a * k[0] + b * k[1] + c * k[2] + d * k[3]
}

#[inline(always)]
fn sideways<S: Simd>(s: S, wide: &[Dot], taps: &[Taps], out: &mut [Dot]) {
    for (o, (i, k)) in out.iter_mut().zip(taps) {
        let k = k.map(|k| f32x4::splat(s, k));
        mix(s, i.map(|i| &wide[i]), &k).store_slice(o);
    }
}

#[inline(always)]
fn shut<S: Simd>(s: S, v: f32x4<S>, solid: bool) -> u32x4<S> {
    let top = if solid { 255.0 } else { v[3].clamp(0.0, 255.0) };
    (v.min(f32x4::splat(s, top)).max(0.0) + 0.5).to_int::<i32x4<S>>().bitcast()
}

#[inline(always)]
fn join<S: Simd>(s: S, lines: [&[Dot]; 4], k: &[f32; 4], solid: bool, out: &mut [u8]) {
    let k = k.map(|k| f32x4::splat(s, k));
    let n = out.len() / 4;
    let lines = lines.map(|l| &l[..n]);
    let (four, rest) = out.as_chunks_mut::<16>();
    let whole = four.len();
    for (i, o) in four.iter_mut().enumerate() {
        let [a, b, c, d] = [0, 1, 2, 3].map(|n| shut(s, mix(s, lines.map(|l| &l[i * 4 + n]), &k), solid));
        a.narrow(b).narrow(c.narrow(d)).store_slice(o);
    }
    for (i, o) in rest.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let v = shut(s, mix(s, lines.map(|l| &l[whole * 4 + i]), &k), solid);
        *o = [0, 1, 2, 3].map(|n| v[n] as u8);
    }
}

#[inline(always)]
fn all<S: Simd>(s: S, px: &[u8], (sw, sh): (usize, usize), solid: bool, [sx, sy, tx, ty]: [f64; 4], at: [u16; 4], out: &mut [u8]) {
    let w = (at[2] - at[0]).max(1);
    let h = (out.len() / 4 / w as usize) as u16;
    let across = pull(tx, sx, sw, at[0], at[0] + w);
    let down = pull(ty, sy, sh, at[1], at[1] + h);
    let (first, last) = across.iter().fold((usize::MAX, 0), |(a, b), (i, _)| (a.min(i[0]), b.max(i[3])));
    let across: Vec<Taps> = across.into_iter().map(|(i, w)| (i.map(|v| v - first), w)).collect();
    let mut wide = vec![[0.0f32; 4]; last - first + 1];
    let mut lines: Vec<(usize, Vec<Dot>)> = (0..5).map(|_| (usize::MAX, vec![[0.0; 4]; w as usize])).collect();
    for (row, (rows, k)) in out.chunks_exact_mut(w as usize * 4).zip(&down) {
        for y in rows {
            if lines.iter().any(|l| l.0 == *y) {
                continue;
            }
            let Some(free) = lines.iter().position(|l| !rows.contains(&l.0)) else { continue };
            read(s, &px[(y * sw + first) * 4..(y * sw + last + 1) * 4], &mut wide);
            lines[free].0 = *y;
            sideways(s, &wide, &across, &mut lines[free].1);
        }
        let line = |y: usize| lines.iter().find(|l| l.0 == y).map_or(&lines[0].1[..], |l| &l.1[..]);
        join(s, rows.map(line), k, solid, row);
    }
}

pub fn stretch(px: &[u8], size: (usize, usize), solid: bool, to: [f64; 4], at: [u16; 4], out: &mut [u8]) {
    dispatch!(Level::new(), s => all(s, px, size, solid, to, at, out));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pixel_takes_all_of_its_colour_from_its_neighbours() {
        for (_, w) in pull(3.7, 1.31, 90, 0, 110) {
            assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{w:?}");
        }
    }

    fn plainly(px: &[u8], (sw, sh): (usize, usize), [sx, sy, tx, ty]: [f64; 4], at: [u16; 4]) -> Vec<u8> {
        let (across, down) = (pull(tx, sx, sw, at[0], at[2]), pull(ty, sy, sh, at[1], at[3]));
        let mut out = vec![];
        for (rows, k) in &down {
            for (i, q) in &across {
                let one = |y: usize, n: usize| (0..4).map(|j| px[(y * sw + i[j]) * 4 + n] as f32 * q[j]).reduce(|a, b| a + b).unwrap();
                let v = [0, 1, 2, 3].map(|n| (0..4).map(|j| one(rows[j], n) * k[j]).reduce(|a, b| a + b).unwrap());
                out.extend(v.map(|x| (x.min(v[3].clamp(0.0, 255.0)).max(0.0) + 0.5) as i32 as u8));
            }
        }
        out
    }

    #[test]
    fn the_quick_way_gives_the_bytes_of_the_plain_one() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut dice = |n: usize| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as usize % n
        };
        for n in 0..300 {
            let (w, h, solid) = (1 + dice(40), 1 + dice(30), n % 2 == 0);
            let px: Vec<u8> = (0..w * h).flat_map(|_| {
                let a = if solid { 255 } else { [0, 255, dice(256)][dice(3)] };
                [dice(a + 1) as u8, dice(a + 1) as u8, if dice(3) == 0 { a as u8 } else { 0 }, a as u8]
            }).collect();
            let to = [[1.0, 0.4, 1.7, 3.1][dice(4)] + dice(100) as f64 / 900.0, [1.0, 0.6, 2.3][dice(3)], dice(100) as f64 / 10.0 - 6.0, dice(100) as f64 / 10.0 - 6.0];
            let (x, y) = (dice(9) as u16, dice(9) as u16);
            let at = [x, y, x + 1 + dice(50) as u16, y + 1 + dice(20) as u16];
            let mut got = vec![0; (at[2] - at[0]) as usize * (at[3] - at[1]) as usize * 4];
            stretch(&px, (w, h), solid, to, at, &mut got);
            assert!(got == plainly(&px, (w, h), to, at), "{n}: {w} x {h}, {to:?} {at:?}");
        }
    }
}
