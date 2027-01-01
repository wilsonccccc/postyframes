use std::{f32::consts::TAU, sync::OnceLock};

const WIDE: usize = 1024;
const STEPS: f32 = 8.0;
const LEVELS: usize = 5;

pub const NAMES: [&str; 7] = ["denim", "linen", "knit", "felt", "leather", "wood", "board"];

pub struct Tile {
    levels: Vec<Vec<[f32; 2]>>,
}

pub fn worn(list: &[crate::effects::Effect]) -> bool {
    list.iter().any(|e| NAMES.contains(&e.spec().name))
}

fn rough(x: usize, y: usize, z: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ z.wrapping_mul(0xc2b2_ae3d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

fn noise(u: f32, v: f32, cells: [usize; 2], seed: u32) -> f32 {
    let (x, y) = (u.rem_euclid(1.0) * cells[0] as f32, v.rem_euclid(1.0) * cells[1] as f32);
    let (i, j) = (x.floor(), y.floor());
    let bent = |v: f32| v * v * (3.0 - 2.0 * v);
    let (a, b) = (bent(x - i), bent(y - j));
    let at = |di: usize, dj: usize| rough((i as usize + di) % cells[0], (j as usize + dj) % cells[1], seed);
    (at(0, 0) * (1.0 - a) + at(1, 0) * a) * (1.0 - b) + (at(0, 1) * (1.0 - a) + at(1, 1) * a) * b - 0.5
}

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let k = ((v - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn denim(u: f32, v: f32) -> [f32; 2] {
    let n = WIDE as f32 / STEPS;
    let sway = 0.35 * noise(u, v, [24, 12], 3);
    let (x, y) = (u * n + sway, v * n);
    let rib = (x + y * 0.5).rem_euclid(1.0);
    let warp = ((x.floor().rem_euclid(n)) as usize, (y * 0.5).floor() as usize);
    let own = rough(warp.0, warp.1, 5) - 0.5;
    let ridge = smooth(0.0, 0.3, rib) * (1.0 - smooth(0.55, 0.95, rib));
    let slub = noise(u, v, [256, 20], 7) + 0.6 * noise(u, v, [512, 48], 8);
    let fleck = smooth(0.34, 0.5, noise(u, v, [340, 110], 9)) * ridge;
    [0.30 * (ridge - 0.5) + 0.07 * own + 0.28 * slub, 0.16 * ridge * (0.7 + own) + 0.34 * fleck]
}

fn linen(u: f32, v: f32) -> [f32; 2] {
    let n = WIDE as f32 / STEPS;
    let (x, y) = (u * n + 0.5 * noise(u, v, [20, 40], 11), v * n + 0.5 * noise(u, v, [40, 20], 12));
    let (i, j) = (x.floor().rem_euclid(n) as usize, y.floor().rem_euclid(n) as usize);
    let (p, q) = (x.rem_euclid(1.0) - 0.5, y.rem_euclid(1.0) - 0.5);
    let up = (i + j).is_multiple_of(2);
    let (across, along, tone) = if up { (p, q, rough(i, 0, 13)) } else { (q, p, rough(0, j, 14)) };
    let thread = (1.0 - (across * 2.0).powi(2)).max(0.0).sqrt() * (1.0 - 0.45 * (along * 2.0).powi(2));
    let slub = noise(u, v, if up { [128, 14] } else { [14, 128] }, 15);
    [0.42 * (thread - 0.66) + 0.10 * (tone - 0.5) + 0.18 * slub, 0.07 * thread]
}

fn knit(u: f32, v: f32) -> [f32; 2] {
    let n = WIDE as f32 / STEPS / 4.0;
    let x = u * n + 0.12 * noise(u, v, [16, 16], 21);
    let p = x.rem_euclid(1.0) - 0.5;
    let y = v * n * 1.25 + 0.12 * noise(u, v, [16, 16], 22) - p.abs() * 1.1;
    let q = y.rem_euclid(1.0) - 0.5;
    let leg = (p.abs() - 0.25) / 0.25;
    let loop_ = (1.0 - leg * leg).max(0.0).sqrt() * (1.0 - (q * 1.9).powi(2)).max(0.0).sqrt();
    let hair = noise(u, v, [300, 160], 23) + noise(u, v, [140, 300], 24);
    [0.52 * (loop_ - 0.6) + 0.12 * hair, 0.06 * loop_]
}

fn felt(u: f32, v: f32) -> [f32; 2] {
    let warp = 0.02 * noise(u, v, [12, 12], 31);
    let hair = noise(u + warp, v, [420, 60], 32) + noise(u, v + warp, [60, 420], 33) + noise(u + v, v - u, [300, 50], 34);
    let soft = noise(u, v, [70, 70], 35);
    [0.17 * hair + 0.14 * soft, 0.05 + 0.05 * hair]
}

fn leather(u: f32, v: f32) -> [f32; 2] {
    let n = 64usize;
    let (x, y) = ((u + 0.006 * noise(u, v, [60, 60], 41)) * n as f32, (v + 0.006 * noise(u, v, [60, 60], 42)) * n as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (mut one, mut two, mut tone) = (9.0f32, 9.0f32, 0.0);
    for b in -1..=1 {
        for a in -1..=1 {
            let (c, d) = ((i + a).rem_euclid(n as i32) as usize, (j + b).rem_euclid(n as i32) as usize);
            let (dx, dy) = ((i + a) as f32 + 0.15 + 0.7 * rough(c, d, 43) - x, (j + b) as f32 + 0.15 + 0.7 * rough(c, d, 44) - y);
            let far = (dx * dx + dy * dy).sqrt();
            if far < one {
                (two, one, tone) = (one, far, rough(c, d, 45) - 0.5 - 0.35 * (dx + dy));
            } else if far < two {
                two = far;
            }
        }
    }
    let swell = smooth(0.0, 0.55, two - one);
    let fold = noise(u, v, [9, 7], 47) + 0.5 * noise(u, v, [21, 17], 48);
    [0.34 * swell + 0.13 * tone + 0.16 * fold + 0.05 * noise(u, v, [256, 256], 46), 0.09 * swell * swell * (0.6 - tone).max(0.0)]
}

fn wood(u: f32, v: f32) -> [f32; 2] {
    let wave = 0.055 * noise(u, v, [3, 5], 51) + 0.018 * noise(u, v, [7, 14], 52);
    let ring = (v + wave) * 15.0;
    let deep = 0.5 + 0.5 * (ring * TAU + 1.3 * (ring * TAU).sin()).sin();
    let fine = noise(u, v + wave, [14, 300], 53) + 0.6 * noise(u, v + wave, [30, 510], 54);
    let pore = smooth(0.3, 0.46, noise(u, v + wave, [44, 400], 55));
    [0.26 * (0.5 - deep.powi(3)) + 0.20 * fine - 0.30 * pore, 0.03]
}

fn board(u: f32, v: f32) -> [f32; 2] {
    let wipe = noise(u + 0.03 * (v * TAU).sin(), v, [5, 26], 61) + 0.7 * noise(u, v, [9, 90], 62);
    let cloud = noise(u, v, [5, 5], 63) + 0.5 * noise(u, v, [11, 11], 64);
    let dust = noise(u, v, [500, 500], 65);
    [0.10 * dust, (0.07 + 0.10 * wipe + 0.12 * cloud + 0.05 * dust).max(0.0)]
}

fn made(draw: fn(f32, f32) -> [f32; 2]) -> Tile {
    let at = |i: usize| (i as f32 + 0.5) / WIDE as f32;
    let mut first: Vec<[f32; 2]> = (0..WIDE * WIDE).map(|i| draw(at(i % WIDE), at(i / WIDE))).collect();
    let mean = first.iter().map(|p| p[0]).sum::<f32>() / first.len() as f32;
    first.iter_mut().for_each(|p| p[0] -= mean);
    let mut levels = vec![first];
    for k in 1..LEVELS {
        let (up, w) = (&levels[k - 1], WIDE >> k);
        let next = (0..w * w).map(|i| {
            let (x, y) = (i % w * 2, i / w * 2);
            let all = [y * w * 2 + x, y * w * 2 + x + 1, (y + 1) * w * 2 + x, (y + 1) * w * 2 + x + 1].map(|n| up[n]);
            [0, 1].map(|c| all.iter().map(|p| p[c]).sum::<f32>() / 4.0)
        }).collect();
        levels.push(next);
    }
    Tile { levels }
}

pub fn tile(name: &str) -> Option<&'static Tile> {
    static ALL: [OnceLock<Tile>; NAMES.len()] = [const { OnceLock::new() }; NAMES.len()];
    let draw = [denim, linen, knit, felt, leather, wood, board];
    let k = NAMES.iter().position(|n| *n == name)?;
    Some(ALL[k].get_or_init(|| made(draw[k])))
}

pub struct Look<'a> {
    map: &'a [[f32; 2]],
    wide: usize,
    per: f32,
}

impl Tile {
    pub fn look(&self, thread: f32, scale: f32) -> Look<'_> {
        let fine = STEPS / (thread * scale).max(1e-4);
        let k = (fine.log2().round().max(0.0) as usize).min(LEVELS - 1);
        Look { map: &self.levels[k], wide: WIDE >> k, per: STEPS / thread / (1 << k) as f32 }
    }
}

impl Look<'_> {
    pub fn line(&self, y: f32, out: &mut Vec<[f32; 2]>) {
        let y = y * self.per - 0.5;
        let (b, j, w) = (y - y.floor(), y.floor() as i32 as usize & (self.wide - 1), self.wide);
        let l = (j + 1) & (w - 1);
        out.clear();
        out.extend(self.map[j * w..][..w].iter().zip(&self.map[l * w..][..w]).map(|(p, q)| [p[0] * (1.0 - b) + q[0] * b, p[1] * (1.0 - b) + q[1] * b]));
    }

    pub fn along(&self, line: &[[f32; 2]], x: f32) -> [f32; 2] {
        let x = x * self.per - 0.5;
        let (a, i) = (x - x.floor(), x.floor() as i32 as usize & (self.wide - 1));
        let (p, q) = (line[i], line[(i + 1) & (self.wide - 1)]);
        [p[0] * (1.0 - a) + q[0] * a, p[1] * (1.0 - a) + q[1] * a]
    }

    pub fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let (x, y) = (x * self.per - 0.5, y * self.per - 0.5);
        let (i, j) = (x.floor(), y.floor());
        let (a, b) = (x - i, y - j);
        let (w, m) = (self.wide, self.wide - 1);
        let (i, j) = (i as i32 as usize & m, j as i32 as usize & m);
        let (k, l) = ((i + 1) & m, (j + 1) & m);
        let four = [self.map[j * w + i], self.map[j * w + k], self.map[l * w + i], self.map[l * w + k]];
        [0, 1].map(|c| (four[0][c] * (1.0 - a) + four[1][c] * a) * (1.0 - b) + (four[2][c] * (1.0 - a) + four[3][c] * a) * b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_a_material_is_the_material_itself() {
        for thread in [5.0, 9.0, 30.0] {
            let l = tile("linen").unwrap().look(thread, 1.0);
            let mut line = vec![];
            for y in [-40.3, 0.0, 77.7, 3000.1] {
                l.line(y, &mut line);
                for x in (-300..2000).map(|x| x as f32 * 1.37) {
                    let (a, b) = (l.at(x, y), l.along(&line, x));
                    assert!((a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5, "{x} {y} {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_material_has_no_seam_keeps_the_brightness_and_is_calm_when_it_is_small() {
        for name in NAMES {
            let t = tile(name).unwrap();
            let l = t.look(STEPS, 1.0);
            let step = |x: f32| (0..WIDE).map(|y| (l.at(x, y as f32)[0] - l.at(x + 1.0, y as f32)[0]).abs()).sum::<f32>() / WIDE as f32;
            let inside = (1..120).map(|k| step(k as f32 * STEPS - 0.5)).fold(0.0, f32::max);
            assert!(step(WIDE as f32 - 0.5) <= inside * 1.25 + 0.01, "{name}: {} {inside}", step(WIDE as f32 - 0.5));
            let spread = |k: usize| (t.levels[k].iter().map(|p| p[0] * p[0]).sum::<f32>() / t.levels[k].len() as f32).sqrt();
            let mean = t.levels[0].iter().map(|p| p[0]).sum::<f32>() / (WIDE * WIDE) as f32;
            assert!(mean.abs() < 1e-3 && spread(0) > 0.02 && spread(4) < spread(0), "{name}: {mean} {} {}", spread(0), spread(4));
        }
    }
}
