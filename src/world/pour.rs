use super::{add, colour, cross, dot, mul, norm, noise, smooth, sub, Lit, Mat, Mesh, Prop, Thing, V3, World};
use std::sync::{Arc, OnceLock};

const ROUND: usize = 56;
const RINGS: usize = 14;
const WALL: usize = 10;
const LONG: usize = 56;
const SIDE: usize = 14;
const DROPS: usize = 12;
const LEVELS: usize = 48;
const TICK: f64 = 1.0 / 30.0;
const LIKE: &str = "<pour from=\"#jug\" into=\"#cup\" at=\"1s\" over=\"3s\" color=\"#6b3a1e\"/>";

struct Inside {
    mid: [f32; 2],
    low: f32,
    step: f32,
    wide: Vec<[f32; ROUND]>,
    held: Vec<f32>,
}

struct Spill {
    at: f64,
    over: f64,
    pull: f32,
    first: f32,
    thick: f32,
    drift: V3,
    back: V3,
    lead: f32,
    lip: Vec<V3>,
    cup: Vec<V3>,
    inside: Inside,
    full: f32,
    base: f32,
    floor: f32,
    until: OnceLock<f64>,
}

#[derive(Clone)]
pub struct Flow {
    stream: bool,
    all: Arc<OnceLock<Spill>>,
}

pub struct Asked {
    from: Result<V3, String>,
    into: String,
    at: f64,
    over: f64,
    full: Option<f32>,
    ink: V3,
    width: Option<f32>,
    who: [usize; 2],
    all: Arc<OnceLock<Spill>>,
}

fn sphere() -> (Vec<V3>, Vec<[u32; 3]>) {
    let (a, b) = (8usize, 5usize);
    let mut pos = vec![[0.0, 1.0, 0.0]];
    for j in 1..b {
        let (s, c) = (std::f32::consts::PI * j as f32 / b as f32).sin_cos();
        pos.extend((0..a).map(|i| { let (x, z) = (std::f32::consts::TAU * i as f32 / a as f32).sin_cos(); [x * s, c, z * s] }));
    }
    pos.push([0.0, -1.0, 0.0]);
    let last = pos.len() as u32 - 1;
    let at = |j: usize, i: usize| (1 + (j - 1) * a + i % a) as u32;
    let mut tri = vec![];
    for i in 0..a {
        tri.push([0, at(1, i), at(1, i + 1)]);
        (1..b - 1).for_each(|j| tri.extend([[at(j, i), at(j + 1, i), at(j + 1, i + 1)], [at(j, i), at(j + 1, i + 1), at(j, i + 1)]]));
        tri.push([last, at(b - 1, i + 1), at(b - 1, i)]);
    }
    (pos, tri)
}

fn tube(rows: usize, around: usize, from: u32) -> Vec<[u32; 3]> {
    let at = |j: usize, i: usize| from + (j * around + i % around) as u32;
    (0..rows - 1).flat_map(|j| (0..around).flat_map(move |i| [[at(j, i), at(j + 1, i), at(j + 1, i + 1)], [at(j, i), at(j + 1, i + 1), at(j, i + 1)]])).collect()
}

fn net(stream: bool) -> Vec<[u32; 3]> {
    if stream {
        let mut tri = tube(LONG, SIDE, 0);
        let (p, t) = sphere();
        for d in 0..DROPS {
            let from = (LONG * SIDE + d * p.len()) as u32;
            tri.extend(t.iter().map(|t| t.map(|v| v + from)));
        }
        tri
    } else {
        let mut tri = tube(RINGS + WALL, ROUND, 0);
        let last = ((RINGS + WALL) * ROUND) as u32;
        let end = last - ROUND as u32;
        (0..ROUND as u32).for_each(|i| tri.push([end + i, last, end + (i + 1) % ROUND as u32]));
        tri
    }
}

fn smoothed(pos: &[V3], tri: &[[u32; 3]]) -> Vec<V3> {
    let mut n = vec![[0.0; 3]; pos.len()];
    for t in tri {
        let [a, b, c] = t.map(|k| pos[k as usize]);
        let f = cross(sub(b, a), sub(c, a));
        t.iter().for_each(|k| n[*k as usize] = add(n[*k as usize], f));
    }
    n.into_iter().map(norm).collect()
}

fn blend(a: f32, b: f32, k: f32) -> f32 {
    a.max(0.003).powf(1.0 - k) * b.max(0.003).powf(k)
}

fn along(v: &[V3], k: f64) -> V3 {
    let k = k.clamp(0.0, (v.len() - 1) as f64);
    let (i, f) = (k as usize, k.fract() as f32);
    add(v[i], mul(sub(v[(i + 1).min(v.len() - 1)], v[i]), f))
}

impl Inside {
    fn of(all: &[Lit], name: &str) -> Result<Inside, String> {
        let high = all.iter().flat_map(|l| l.p).map(|p| p[1]).fold(f32::MIN, f32::max);
        let base = all.iter().flat_map(|l| l.p).map(|p| p[1]).fold(f32::MAX, f32::min);
        let tall = high - base;
        let (lo, hi) = all.iter().flat_map(|l| l.p).filter(|p| p[1] > high - tall * 0.03).fold(([f32::MAX; 2], [f32::MIN; 2]), |(a, b), p| ([a[0].min(p[0]), a[1].min(p[2])], [b[0].max(p[0]), b[1].max(p[2])]));
        let mid = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
        let floor = all.iter().filter_map(|l| {
            let q = l.p.map(|p| [p[0] - mid[0] - 1e-4, p[2] - mid[1] - 2e-4]);
            let side = |a: [f32; 2], b: [f32; 2]| a[0] * b[1] - a[1] * b[0];
            let k = [side(q[1], q[2]), side(q[2], q[0]), side(q[0], q[1])];
            let sum = k[0] + k[1] + k[2];
            (sum.abs() > 1e-12 && (k.iter().all(|v| *v >= 0.0) || k.iter().all(|v| *v <= 0.0))).then(|| (k[0] * l.p[0][1] + k[1] * l.p[1][1] + k[2] * l.p[2][1]) / sum)
        }).fold(f32::MIN, f32::max);
        if floor == f32::MIN {
            return Err(format!("<pour>: {name} has no bottom, so nothing stays in it. Pour into a cup, a glass or a bowl"));
        }
        if floor > high - tall * 0.12 {
            return Err(format!("<pour>: {name} is closed at the top, so nothing runs into it. Give it an opening: a lathe whose profile goes up outside and down inside, like profile=\"0 0, 0.8 0, 1 1, 0.92 1, 0.74 0.08, 0 0.08\""));
        }
        let step = (high - floor) / LEVELS as f32;
        let mut wide = vec![];
        for k in 0..LEVELS {
            let y = floor + (k as f32 + 0.5) * step;
            let mut near = [f32::MAX; ROUND];
            for l in all {
                let up = l.p.map(|p| p[1] - y);
                if up.iter().all(|v| *v > 0.0) || up.iter().all(|v| *v <= 0.0) {
                    continue;
                }
                let cut: Vec<[f32; 2]> = (0..3).filter_map(|i| {
                    let j = (i + 1) % 3;
                    ((up[i] > 0.0) != (up[j] > 0.0)).then(|| {
                        let k = up[i] / (up[i] - up[j]);
                        [0, 2].map(|c| l.p[i][c] + (l.p[j][c] - l.p[i][c]) * k - mid[c / 2])
                    })
                }).collect();
                let [a, b] = cut[..] else { continue };
                for (i, r) in near.iter_mut().enumerate() {
                    let (s, c) = (std::f32::consts::TAU * i as f32 / ROUND as f32).sin_cos();
                    let (u, v) = (a[0] * s - a[1] * c, b[0] * s - b[1] * c);
                    if (u > 0.0) == (v > 0.0) {
                        continue;
                    }
                    let k = u / (u - v);
                    let far = (a[0] + (b[0] - a[0]) * k) * c + (a[1] + (b[1] - a[1]) * k) * s;
                    if far > 1e-5 {
                        *r = r.min(far);
                    }
                }
            }
            if near.iter().filter(|r| **r == f32::MAX).count() > ROUND / 10 {
                break;
            }
            for i in 0..ROUND {
                if near[i] == f32::MAX {
                    near[i] = (1..ROUND).map(|d| near[(i + d) % ROUND]).find(|r| *r != f32::MAX).unwrap_or(0.0);
                }
            }
            wide.push(near);
        }
        if wide.len() < 5 {
            return Err(format!("<pour>: {name} has no walls that hold a liquid. Pour into a cup, a glass or a bowl"));
        }
        let mut held = vec![0.0];
        for r in &wide {
            held.push(held[held.len() - 1] + r.iter().map(|r| r * r).sum::<f32>());
        }
        Ok(Inside { mid, low: floor, step, wide, held })
    }

    fn rim(&self) -> f32 {
        self.low + self.step * self.wide.len() as f32
    }

    fn mean(&self, k: usize) -> f32 {
        self.wide[k].iter().sum::<f32>() / ROUND as f32
    }

    fn radius(&self, y: f32, i: usize) -> f32 {
        let k = ((y - self.low) / self.step - 0.5).clamp(0.0, (self.wide.len() - 1) as f32);
        let (a, f) = (k as usize, k.fract());
        self.wide[a][i] + (self.wide[(a + 1).min(self.wide.len() - 1)][i] - self.wide[a][i]) * f
    }

    fn holds(&self, full: f32) -> f32 {
        let k = full * self.wide.len() as f32;
        let (a, f) = (k as usize, k.fract());
        let b = (a + 1).min(self.held.len() - 1);
        self.held[a.min(b)] + (self.held[b] - self.held[a.min(b)]) * f
    }

    fn level(&self, want: f32, full: f32) -> f32 {
        let top = full * self.wide.len() as f32;
        let k = (0..self.wide.len()).find(|k| self.held[k + 1] >= want).unwrap_or(self.wide.len() - 1);
        self.low + self.step * (k as f32 + (want - self.held[k]) / (self.held[k + 1] - self.held[k]).max(1e-12)).min(top)
    }
}

impl Spill {
    fn lands(&self, from: f32, on: f32) -> f32 {
        let high = (from - on).max(1e-4);
        ((self.first * self.first + 2.0 * self.pull * high).sqrt() - self.first) / self.pull
    }

    fn moved(&self, t: f64) -> V3 {
        along(&self.cup, t / TICK)
    }

    fn lip(&self, t: f64) -> V3 {
        along(&self.lip, (t - self.at) / TICK)
    }

    fn start(&self) -> f64 {
        self.at + self.lands(self.lip[0][1], self.floor) as f64
    }

    fn level(&self, t: f64) -> Option<(f32, f32)> {
        let from = self.start();
        let part = ((t - from) / self.over) as f32;
        (part > 0.0).then(|| (self.inside.level(self.base + (self.inside.holds(self.full) - self.base) * part.min(1.0), self.full), part))
    }

    fn hit(&self, t: f64, on: f32) -> V3 {
        let lip = self.lip(t);
        let s = self.lands(lip[1], on);
        let back = self.lip(t - s as f64);
        [back[0] + self.drift[0] * s, on, back[2] + self.drift[2] * s]
    }

    fn stream(&self, t: f64) -> Vec<V3> {
        let shift = self.moved(t);
        let on = self.level(t).map_or(self.floor, |l| l.0) + shift[1];
        let lip = self.lip(t);
        let end = self.lands(lip[1], on);
        let (since, left) = ((t - self.at) as f32, (t - self.at - self.over) as f32);
        let (from, to) = (left.max(-self.lead), since.min(end));
        let whole = to - from > 1e-4;
        let mut out = Vec::with_capacity(LONG * SIDE + DROPS * 42);
        let spot = |s: f32| {
            if s < 0.0 {
                let k = -s / self.lead;
                return add(lip, add(mul(self.back, k * self.thick * 5.0), [0.0, self.thick * (0.55 + 0.25 * k), 0.0]));
            }
            let lift = self.thick * 0.55 * (1.0 - smooth(0.0, 0.12, s)) * (self.lead * 10.0);
            let l = self.lip(t - s as f64);
            [l[0] + self.drift[0] * s, l[1] + lift - self.first * s - 0.5 * self.pull * s * s, l[2] + self.drift[2] * s]
        };
        let when = |j: usize| if whole { from + (to - from) * j as f32 / (LONG - 1) as f32 } else { 0.0 };
        let mut line: Vec<V3> = (0..LONG).map(|j| spot(when(j))).collect();
        for _ in 0..if self.lead > 0.0 { 10 } else { 0 } {
            let old = line.clone();
            (1..LONG - 1).for_each(|j| line[j] = add(old[j], mul(sub(mul(add(old[j - 1], old[j + 1]), 0.5), old[j]), 1.0 - smooth(0.05, 0.12, when(j)))));
        }
        let flat = if self.back == [0.0; 3] { [0.0, 0.0, 1.0] } else { [self.back[2], 0.0, -self.back[0]] };
        for j in 0..LONG {
            let k = j as f32 / (LONG - 1) as f32;
            let (s, mid) = (when(j), line[j]);
            let run = sub(line[(j + 1).min(LONG - 1)], line[j.saturating_sub(1)]);
            let way = if dot(run, run) > 1e-12 { norm(run) } else { [0.0, -1.0, 0.0] };
            let side = norm(cross(way, flat));
            let other = cross(way, side);
            let bed = (1.0 - smooth(-0.05, 0.1, s)) * (self.lead * 10.0);
            let s = s.max(0.0);
            let thin = (self.first / (self.first + self.pull * s)).sqrt().max(0.42);
            let born = (t as f32 - s) * 11.0;
            let wave = 1.0 + (noise([born, 3.7, 1.0]) * 0.34 + noise([born * 2.3, 8.1, 4.0]) * 0.16) * smooth(0.0, 0.5, s / end.max(1e-4));
            let tail = if left > 0.0 { smooth(0.0, 0.3, k).sqrt() } else { 1.0 };
            let head = if since < end { (1.0 - ((k - 0.93) / 0.07).max(0.0).powi(2)).max(0.0).sqrt() } else { 1.0 + 0.8 * smooth(0.96, 1.0, k) };
            let r = if whole { self.thick * thin * wave * tail * head } else { 0.0 };
            for i in 0..SIDE {
                let a = std::f32::consts::TAU * i as f32 / SIDE as f32;
                let swirl = 1.0 + 0.13 * (2.0 * a + born * 0.7).cos();
                out.push(add(mid, add(mul(side, a.cos() * r * swirl * (1.0 - 0.45 * bed)), mul(other, a.sin() * r * swirl * (1.0 + 0.5 * bed)))));
            }
        }
        let (ball, _) = sphere();
        let wet = self.level(t);
        let here = self.hit(t, on);
        let room = self.inside.mean((((on - shift[1] - self.inside.low) / self.inside.step) as usize).min(self.inside.wide.len() - 1));
        for d in 0..DROPS {
            let (long, seed) = (0.42 + 0.02 * d as f64, d as f32 * 7.3);
            let turn = (t - self.at) / long + d as f64 / DROPS as f64;
            let (n, k) = (turn.floor() as f32, turn.fract() as f32);
            let born = t - k as f64 * long;
            let live = wet.is_some() && born > self.start() + 0.05 && born < self.start() + self.over;
            let luck = |c: f32| noise([n * 3.1 + seed, c, 2.0]) + 0.5;
            let a = std::f32::consts::TAU * (luck(1.0) * 3.0 + d as f32 / DROPS as f32);
            let far = room * (0.25 + 0.4 * luck(5.0)) * k;
            let high = room * (0.12 + 0.3 * luck(9.0)) * 4.0 * k * (1.0 - k);
            let mid = [here[0] + a.cos() * far, on + high, here[2] + a.sin() * far];
            let dx = [mid[0] - self.inside.mid[0] - shift[0], mid[2] - self.inside.mid[1] - shift[2]];
            let r = if live && dx[0].hypot(dx[1]) < room * 0.9 { self.thick * (0.16 + 0.16 * luck(13.0)) } else { 0.0 };
            out.extend(ball.iter().map(|p| add(mid, mul(*p, r))));
        }
        out
    }

    fn fill(&self, t: f64) -> Vec<V3> {
        let shift = self.moved(t);
        let many = (RINGS + WALL) * ROUND + 1;
        let (mx, mz) = (self.inside.mid[0] + shift[0], self.inside.mid[1] + shift[2]);
        let low = self.inside.low + 0.004 * (self.inside.rim() - self.inside.low);
        let Some((level, _)) = self.level(t).filter(|_| self.until.get().is_none_or(|u| t < *u)) else { return vec![[mx, low + shift[1], mz]; many] };
        let spread = if self.base > 0.0 { 1.0 } else { smooth(0.0, 0.16, (t - self.start()) as f32).sqrt() };
        let still = smooth(0.0, 1.3, (t - self.start() - self.over) as f32);
        let hit = self.hit(t.min(self.start() + self.over), level + shift[1]);
        let room = self.inside.mean((((level - self.inside.low) / self.inside.step) as usize).min(self.inside.wide.len() - 1));
        let now = t as f32;
        let calm = 1.0 - smooth(0.0, 0.22, (t - self.start() - self.over) as f32);
        let tall = (1.0 - still) * smooth(0.0, 0.3, (t - self.start()) as f32) * room;
        let rise = |x: f32, z: f32| {
            let d = (x - hit[0]).hypot(z - hit[2]) / room;
            let ring = (d * 21.0 - now * 19.0).sin() * 0.017 * (-d * 1.5).exp() + (d * 34.0 - now * 27.0).sin() * 0.006 * (-d * 2.2).exp();
            let slosh = noise([x / room * 2.4, z / room * 2.4, now * 2.6]) * 0.03;
            let well = 0.05 * (-(d / 0.13).powi(2)).exp() - 0.05 * (-(d / 0.07).powi(2)).exp();
            (ring + slosh + well * calm) * tall
        };
        let mut out = Vec::with_capacity(many);
        let top = level.max(low + 1e-4);
        for j in 0..RINGS {
            let k = j as f32 / (RINGS - 1) as f32;
            for i in 0..ROUND {
                let (s, c) = (std::f32::consts::TAU * i as f32 / ROUND as f32).sin_cos();
                let r = self.inside.radius(top, i) * 0.992 * k * spread;
                let (x, z) = (mx + c * r, mz + s * r);
                let creep = 0.018 * room * smooth(0.93, 1.0, k) * spread;
                out.push([x, (top + rise(x, z) * (1.0 - 0.4 * k)).max(low) + creep + shift[1], z]);
            }
        }
        for j in 0..WALL {
            let k = (j + 1) as f32 / WALL as f32;
            for i in 0..ROUND {
                let (s, c) = (std::f32::consts::TAU * i as f32 / ROUND as f32).sin_cos();
                let y = low + (top - low) * (1.0 - k);
                let r = self.inside.radius(y, i) * 0.992 * spread;
                out.push([mx + c * r, y + shift[1], mz + s * r]);
            }
        }
        out.push([mx, low + shift[1], mz]);
        out
    }
}

impl Flow {
    pub fn mesh(&self, t: f64, tri: &[[u32; 3]]) -> Option<(Vec<V3>, Vec<V3>)> {
        let s = self.all.get()?;
        let pos = if self.stream { s.stream(t) } else { s.fill(t) };
        let nor = smoothed(&pos, tri);
        Some((pos, nor))
    }
}

fn blank(from: &Thing, stream: bool, mat: Mat, shine: f32, all: &Arc<OnceLock<Spill>>) -> Thing {
    let tri = net(stream);
    let many = tri.iter().flatten().max().map_or(0, |m| *m as usize + 1);
    let still = |v: f32| super::Num::Still(v);
    let mut th = super::morph::twin(from, vec![mat], Some(shine), None);
    th.mesh.tri_mat = vec![0; tri.len()];
    (th.mesh.pos, th.mesh.nor, th.mesh.uv, th.mesh.tri) = (vec![[0.0; 3]; many], vec![[0.0, 1.0, 0.0]; many], vec![[0.0; 2]; many], tri);
    (th.pos, th.turn, th.scale, th.size) = ((0..3).map(|_| still(0.0)).collect(), (0..3).map(|_| still(0.0)).collect(), (0..3).map(|_| still(1.0)).collect(), None);
    (th.fade, th.show, th.inside, th.thin, th.oneside, th.shadow, th.coarse) = (still(1.0), None, vec![], false, false, true, false);
    (th.pool, th.wet, th.kind, th.liquid) = (0, 0.0, "pour", !stream);
    th.flow = Some(Flow { stream, all: all.clone() });
    th
}

impl World {
    pub(super) fn pours(&mut self, asked: &[scraper::ElementRef]) -> Result<(), String> {
        for c in asked {
            let g = |k: &str| c.value().attr(k).map(str::trim);
            let has = |v: &str| self.props.iter().any(|p| p.named && p.name == format!("#{}", v.trim_start_matches('#')));
            let names = || self.props.iter().filter(|p| p.named).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
            let into = g("into").ok_or(format!("<pour> needs into, the id of the cup, glass or bowl: {LIKE}"))?;
            if !has(into) {
                return Err(format!("<pour> into=\"{into}\" is not in this world. It has {}", names()));
            }
            let from = g("from").ok_or(format!("<pour> needs from, the id of what it runs out of, or a place like from=\"0 2 0\": {LIKE}"))?;
            let spot: Vec<f32> = from.split_whitespace().filter_map(|v| v.parse().ok()).collect();
            let from = match spot[..] {
                [x, y, z] => Ok([x, y, z]),
                _ if has(from) => Err(from.to_string()),
                _ => return Err(format!("<pour> from=\"{from}\" is not in this world. It has {}. Or give a place: from=\"0 2 0\"", names())),
            };
            let secs = |k: &str| g(k).map(|v| v.trim_end_matches('s').parse::<f64>().ok().filter(|v| *v >= 0.0).ok_or(format!("<pour> {k}=\"{v}\" is a time, like {k}=\"2s\""))).transpose();
            let at = secs("at")?.ok_or(format!("<pour> needs at, when it starts to run: {LIKE}"))?;
            let over = secs("over")?.unwrap_or(2.5).max(0.2);
            let rate = |k: &str, d: f32| g(k).map_or(Ok(d), |v| v.parse::<f32>().ok().filter(|v| (0.0..=1.0).contains(v)).ok_or(format!("<pour> {k}=\"{v}\" is a number from 0 to 1")));
            let full = if g("full").is_some() { Some(rate("full", 0.8)?.clamp(0.05, 0.98)) } else { None };
            let (shine, alpha) = (rate("shine", 0.9)?, rate("opacity", 1.0)?);
            let width = g("width").map(|v| v.parse::<f32>().ok().filter(|v| *v > 0.0).ok_or(format!("<pour> width=\"{v}\" is how thick the stream is, in units, like width=\"0.06\""))).transpose()?;
            let ink = colour(g("color").unwrap_or("#6b3a1e")).map_err(|m| format!("<pour> color: {m}"))?;
            let mat = Mat { alpha, blend: alpha < 1.0, rough: 0.1, ..Mat::plain(ink) };
            let first = self.things.len();
            let all = Arc::new(OnceLock::new());
            let vessel = self.props.iter().find(|p| p.named && p.name == format!("#{}", into.trim_start_matches('#'))).and_then(|p| p.who.first().copied()).unwrap_or(0);
            for stream in [true, false] {
                let th = blank(&self.things[vessel], stream, mat.clone(), shine, &all);
                self.things.push(th);
                self.bulk.push(([0.0; 3], [0.0; 3]));
                self.shy.push(false);
                self.pieces.push(self.pieces[vessel].clone());
            }
            self.props.push(Prop { name: g("id").map_or("the liquid that is poured".into(), |v| format!("#{v}")), named: g("id").is_some(), who: vec![first, first + 1], own: None });
            self.asked.push(Asked { from, into: format!("#{}", into.trim_start_matches('#')), at, over, full, ink, width, who: [first, first + 1], all });
        }
        Ok(())
    }

    pub(super) fn flows(&mut self, long: f64, pull: f64) -> Result<(), String> {
        let mut asked = std::mem::take(&mut self.asked);
        asked.sort_by(|a, b| a.at.total_cmp(&b.at));
        let many: Vec<(usize, usize)> = (0..asked.len()).map(|i| (asked[..i].iter().filter(|a| a.into == asked[i].into).count(), asked.iter().filter(|a| a.into == asked[i].into).count())).collect();
        let mut done: Vec<(String, f32, V3, Arc<OnceLock<Spill>>)> = vec![];
        for (a, (nth, all)) in asked.into_iter().zip(many) {
            let full = a.full.unwrap_or(0.8 * (nth + 1) as f32 / all as f32);
            let who = |n: &str| self.props.iter().find(|p| p.named && p.name == n).map(|p| p.who.clone()).unwrap_or_default();
            let cup = who(&a.into);
            let there = self.shape_of(&cup, a.at);
            let lean = cup.first().map_or(0.0, |k| [0, 2].iter().map(|c| { let v = self.things[*k].turn[*c].at(a.at) % 360.0; (v.abs()).min(360.0 - v.abs()) }).fold(0.0, f32::max));
            if lean > 4.0 {
                return Err(format!("<pour>: {} is tilted by {lean:.0} degrees at {:.1} s, so the liquid would run out. Let it stand upright while it is filled", a.into, a.at));
            }
            if cup.iter().any(|k| self.things[*k].pourable) {
                self.notes.push(format!("<pour into=\"{}\">: there is already something to drink in it, and the new liquid lies on top. For an empty one write fill=\"0\" on it", a.into));
            }
            let inside = Inside::of(&there, &a.into)?;
            let before = done.iter().rev().find(|d| d.0 == a.into).cloned();
            let base = before.as_ref().map_or(0.0, |d| inside.holds(d.1));
            if let Some((_, had, _, old)) = &before {
                let end = old.get().map_or(0.0, |s| s.start() + s.over);
                if a.at < end - 0.05 {
                    return Err(format!("<pour>: at {:.1} s the liquid before still runs into {}, until {end:.1} s. Start this one then, or later", a.at, a.into));
                }
                if full <= had + 0.02 {
                    return Err(format!("<pour>: {} is already filled to {had:.2} when this one starts, so its full must be more, like full=\"{:.2}\"", a.into, (had + 0.15).min(0.98)));
                }
            }
            let floor = if base > 0.0 { inside.level(base, 1.0) } else { inside.low };
            if let Some(w) = a.width.filter(|w| *w > inside.mean(inside.wide.len() - 1) * 1.2) {
                return Err(format!("<pour> width=\"{w}\" is too thick for {}, whose opening is {:.2} wide. Use up to {:.2}", a.into, inside.mean(inside.wide.len() - 1) * 2.0, inside.mean(inside.wide.len() - 1) * 1.2));
            }
            let mid = a.at + a.over * 0.5;
            let ticks = (a.over / TICK).ceil() as usize + 2;
            let rim = inside.rim();
            let lip: Vec<V3> = match &a.from {
                Ok(p) => vec![*p; ticks],
                Err(n) => {
                    let jug = who(&format!("#{}", n.trim_start_matches('#')));
                    let (up, tilted) = (self.shape_of(&jug, 0.0), self.shape_of(&jug, mid));
                    let (lo, hi) = up.iter().flat_map(|l| l.p).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
                    let own = tilted.iter().flat_map(|l| l.p).fold([0.0; 3], add);
                    let own = mul(own, 1.0 / (tilted.len() * 3).max(1) as f32);
                    let way = norm([inside.mid[0] - own[0], 0.0, inside.mid[1] - own[2]]);
                    let best = (0..up.len().min(tilted.len()) * 3).filter(|k| up[k / 3].p[k % 3][1] >= lo + (hi - lo) * 0.7).max_by(|a, b| {
                        let far = |k: usize| { let p = tilted[k / 3].p[k % 3]; p[0] * way[0] + p[2] * way[2] - 0.25 * p[1] };
                        far(*a).total_cmp(&far(*b))
                    }).ok_or(format!("<pour> from=\"{n}\" has no body"))?;
                    (0..ticks).map(|i| self.shape_of(&jug, a.at + i as f64 * TICK)[best / 3].p[best % 3]).collect()
                }
            };
            let (from, wide) = (lip[ticks / 2], inside.mean(inside.wide.len() - 1));
            let name = a.from.as_ref().map_or_else(|n| n.clone(), |_| "the place in from".into());
            if let Some(i) = lip.iter().position(|p| p[1] < rim + 0.02 * (rim - inside.low)) {
                return Err(format!("<pour>: at {:.1} s the lip of {name} is at a height of {:.2}, not above the rim of {}, which is at {rim:.2}. Lift it", a.at + i as f64 * TICK, lip[i][1], a.into));
            }
            let first = (2.0 * pull as f32 * 0.12 * (from[1] - inside.low)).sqrt();
            let mut spill = Spill { at: a.at, over: a.over, pull: pull as f32, first, thick: a.width.map_or(wide * 0.1, |w| w * 0.5), drift: [0.0; 3], back: [0.0; 3], lead: if a.from.is_err() { 0.1 } else { 0.0 }, lip, cup: vec![], inside, full, base, floor, until: OnceLock::new() };
            let off = [spill.inside.mid[0] - from[0], spill.inside.mid[1] - from[2]];
            let far = off[0].hypot(off[1]);
            let drop = from[1] - rim;
            if far > wide * 0.8 + drop * 0.7 + 0.35 * wide {
                return Err(format!("<pour>: the lip of {name} is {far:.2} beside the middle of {}, at x {:.2} z {:.2}, and only {drop:.2} above its rim: it would run past. Move it nearer, or higher", a.into, from[0], from[2]));
            }
            let time = spill.lands(from[1], spill.inside.low + (rim - spill.inside.low) * full * 0.6).max(0.02);
            let go = (far - wide * 0.3).max(0.0).max(far.min(wide * 0.45) * (spill.lead * 10.0)) / far.max(1e-6) / time;
            spill.drift = [off[0] * go, 0.0, off[1] * go];
            spill.back = if far > 1e-4 { [-off[0] / far, 0.0, -off[1] / far] } else { [0.0; 3] };
            let origin = there.iter().take(200).flat_map(|l| l.p).fold([0.0; 3], add);
            spill.cup = (0..=(long / TICK).ceil() as usize + 1).map(|i| {
                let now = self.shape_of(&cup, i as f64 * TICK).iter().take(200).flat_map(|l| l.p).fold([0.0; 3], add);
                mul(sub(now, origin), 1.0 / (there.len().min(200) * 3) as f32)
            }).collect();
            let (start, end) = (spill.start(), spill.start() + a.over);
            if end > long + 0.3 && start < long {
                self.notes.push(format!("<pour into=\"{}\">: it is full only at {end:.1} s, but the scene ends at {long:.1} s. Write over=\"{}s\" to see it filled", a.into, ((long - start - 0.6).max(0.3) * 10.0).floor() / 10.0));
            }
            let mut ink = a.ink;
            if let Some((_, _, old, was)) = &before {
                let (has, now) = (base, spill.inside.holds(full));
                let row = |c: usize| (0..=150).map(|i| { let k = i as f32 / 150.0; let new = (now - has) * k; (start + a.over * k as f64, blend(old[c], a.ink[c], new / (has + new).max(1e-9))) }).collect::<Vec<(f64, f32)>>();
                let fill = &mut self.things[a.who[1]];
                fill.tint = Some((*old, *old, super::Num::Still(0.0), usize::MAX));
                fill.hues = Some([0, 1, 2].map(|c| super::Num::Row(Arc::new(row(c)), 30.0)));
                ink = std::array::from_fn(|c| blend(old[c], a.ink[c], (now - has) / now.max(1e-9)));
                if let Some(w) = was.get() {
                    let _ = w.until.set(start);
                }
            }
            let _ = a.all.set(spill);
            done.push((a.into.clone(), full, ink, a.all.clone()));
            for k in a.who {
                let Some(flow) = self.things[k].flow.clone() else { continue };
                let spots = (0..=8).filter_map(|i| flow.mesh(a.at + (a.over + 0.4) * i as f64 / 8.0, &[])).flat_map(|m| m.0).collect::<Vec<_>>();
                self.bulk[k] = spots.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
                let tri = &self.things[k].mesh.tri;
                if let Some((pos, nor)) = flow.mesh(mid, tri) {
                    let m: &mut Mesh = &mut self.things[k].mesh;
                    (m.pos, m.nor) = (pos, nor);
                }
            }
        }
        Ok(())
    }
}
