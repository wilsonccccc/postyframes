use super::{dot, norm, mul, add, cross, sub, smooth, Lit, Mesh, V3, World};
use std::sync::{Arc, Mutex, OnceLock};

const N: usize = 80;
const TICK: f64 = 1.0 / 30.0;
const SIDES: [(&str, usize, f32); 6] = [("down", 1, -1.0), ("up", 1, 1.0), ("left", 0, -1.0), ("right", 0, 1.0), ("back", 2, -1.0), ("front", 2, 1.0)];

pub struct Press {
    who: Vec<usize>,
    by: Vec<usize>,
    axis: usize,
    sign: f32,
    soft: f32,
    seen: Mutex<Vec<(u64, Arc<Vec<f32>>)>>,
    base: OnceLock<Option<Arc<Ground>>>,
}

pub struct Field {
    axis: usize,
    sign: f32,
    lo: [f32; 2],
    cell: [f32; 2],
    deep: Vec<f32>,
    top: Vec<f32>,
    back: Vec<f32>,
    mid: [f32; 2],
    wider: f32,
    ends: [f32; 2],
}

struct Ground {
    lo: [f32; 2],
    cell: [f32; 2],
    top: Vec<f32>,
    back: Vec<f32>,
}

fn sides(axis: usize) -> [usize; 2] {
    [(axis + 1) % 3, (axis + 2) % 3]
}

fn lay(all: &[Lit], axis: usize, sign: f32, lo: [f32; 2], cell: [f32; 2], out: &mut [f32], keep: fn(f32, f32) -> f32) {
    let [i, j] = sides(axis);
    for l in all {
        let q = l.p.map(|p| [(p[i] - lo[0]) / cell[0], (p[j] - lo[1]) / cell[1], p[axis] * sign]);
        let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let span = |c: usize| {
            let (a, b) = q.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v[c]), b.max(v[c])));
            ((a - 0.5).ceil().max(0.0) as usize, ((b - 0.5).floor().min(N as f32 - 1.0) + 1.0).max(0.0) as usize)
        };
        let ((x0, x1), (y0, y1)) = (span(0), span(1));
        for y in y0..y1 {
            for x in x0..x1 {
                let (a, b) = (x as f32 + 0.5, y as f32 + 0.5);
                let side = |m: usize, n: usize| ((q[n][0] - q[m][0]) * (b - q[m][1]) - (q[n][1] - q[m][1]) * (a - q[m][0])) / area;
                let k = [side(1, 2), side(2, 0), side(0, 1)];
                if k.iter().all(|k| *k >= -1e-4) {
                    let o = &mut out[y * N + x];
                    *o = keep(*o, k[0] * q[0][2] + k[1] * q[1][2] + k[2] * q[2][2]);
                }
            }
        }
    }
}

fn near(x: usize, y: usize) -> impl Iterator<Item = usize> {
    [(x > 0, y * N + x.wrapping_sub(1)), (x + 1 < N, y * N + x + 1), (y > 0, y.wrapping_sub(1).wrapping_mul(N).wrapping_add(x)), (y + 1 < N, (y + 1) * N + x)].into_iter().filter(|c| c.0).map(|c| c.1)
}

fn filled(v: &mut [f32], none: f32) {
    let there: Vec<f32> = v.iter().copied().filter(|x| *x != none).collect();
    let mean = there.iter().sum::<f32>() / there.len().max(1) as f32;
    for _ in 0..4 {
        let old = v.to_vec();
        for y in 0..N {
            for x in 0..N {
                if old[y * N + x] == none {
                    let (n, sum) = near(x, y).map(|k| old[k]).filter(|x| *x != none).fold((0, 0.0), |(n, s), x| (n + 1, s + x));
                    if n > 0 {
                        v[y * N + x] = sum / n as f32;
                    }
                }
            }
        }
    }
    v.iter_mut().filter(|x| **x == none).for_each(|x| *x = mean);
}

fn ground(all: &[Lit], axis: usize, sign: f32) -> Option<Ground> {
    let [i, j] = sides(axis);
    let (lo, hi) = all.iter().flat_map(|l| &l.p).fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[i]), lo[1].min(p[j])], [hi[0].max(p[i]), hi[1].max(p[j])]));
    let cell = [0, 1].map(|c| (hi[c] - lo[c]) / N as f32);
    if cell.iter().any(|c| c.partial_cmp(&1e-7) != Some(std::cmp::Ordering::Greater)) {
        return None;
    }
    let (mut top, mut back) = (vec![f32::MAX; N * N], vec![f32::MIN; N * N]);
    lay(all, axis, sign, lo, cell, &mut top, f32::min);
    lay(all, axis, sign, lo, cell, &mut back, f32::max);
    filled(&mut top, f32::MAX);
    filled(&mut back, f32::MIN);
    Some(Ground { lo, cell, top, back })
}

fn settled(touch: &[f32], cell: [f32; 2], long: f32) -> Vec<f32> {
    let mut d = touch.to_vec();
    let (a, b) = (1.0 / (cell[0] * cell[0]), 1.0 / (cell[1] * cell[1]));
    let pull = 1.0 / (long * long);
    for _ in 0..90 {
        for y in 0..N {
            for x in 0..N {
                let me = d[y * N + x];
                let at = |there: bool, k: usize| if there { d[k] } else { me };
                let i = y * N + x;
                let wide = at(x > 0, i.wrapping_sub(1)) + at(x + 1 < N, i + 1);
                let high = at(y > 0, i.wrapping_sub(N)) + at(y + 1 < N, i + N);
                let want = (a * wide + b * high) / (2.0 * a + 2.0 * b + pull);
                d[i] = (me + (want - me) * 1.7).max(touch[i]).max(0.0);
            }
        }
    }
    d
}

impl Field {
    fn at(&self, v: &[f32], p: V3) -> (f32, [f32; 2]) {
        let [i, j] = sides(self.axis);
        let x = ((p[i] - self.lo[0]) / self.cell[0] - 0.5).clamp(0.0, N as f32 - 1.001);
        let y = ((p[j] - self.lo[1]) / self.cell[1] - 0.5).clamp(0.0, N as f32 - 1.001);
        let (a, b) = (x as usize, y as usize);
        let (fx, fy) = (x - a as f32, y - b as f32);
        let q = |dx: usize, dy: usize| v[(b + dy) * N + a + dx];
        let (up, low) = (q(0, 0) + (q(1, 0) - q(0, 0)) * fx, q(0, 1) + (q(1, 1) - q(0, 1)) * fx);
        let slope = [((q(1, 0) - q(0, 0)) * (1.0 - fy) + (q(1, 1) - q(0, 1)) * fy) / self.cell[0], (low - up) / self.cell[1]];
        (up + (low - up) * fy, slope)
    }

    pub fn push(&self, p: &mut V3, n: Option<&mut V3>) {
        let [i, j] = sides(self.axis);
        let was = *p;
        let (deep, slope) = self.at(&self.deep, was);
        let (top, back) = (self.at(&self.top, was).0, self.at(&self.back, was).0);
        let far = was[self.axis] * self.sign;
        let tall = (self.ends[1] - self.ends[0]).max(1e-5);
        let own = ((far - top) / (back - top).max(1e-5)).clamp(0.0, 1.0);
        let whole = ((far - self.ends[0]) / tall).clamp(0.0, 1.0);
        let part = whole + (own - whole) * smooth(0.45, 0.85, (back - top) / tall);
        let k = 1.0 - part;
        p[self.axis] += self.sign * deep * k;
        let wider = self.wider * 4.0 * part * k;
        p[i] += (was[i] - self.mid[0]) * wider;
        p[j] += (was[j] - self.mid[1]) * wider;
        if let Some(n) = n {
            let face = n[self.axis] * self.sign;
            let mut m = *n;
            m[i] -= slope[0] * k * face;
            m[j] -= slope[1] * k * face;
            *n = norm(m);
        }
    }
}

pub fn finer(m: &mut Mesh, scale: V3) {
    let (lo, hi) = m.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
    let long = [0, 1, 2].map(|i| (hi[i] - lo[i]) * scale[i].abs()).into_iter().fold(0.0, f32::max) / 44.0;
    for _ in 0..9 {
        if m.tri.len() > 60_000 {
            break;
        }
        let mut mids = std::collections::HashMap::new();
        let mut tri = Vec::with_capacity(m.tri.len() * 2);
        let mut mat = vec![];
        for (at, t) in m.tri.clone().into_iter().enumerate() {
            let mut half = |a: u32, b: u32| -> Option<u32> {
                let (p, q) = (m.pos[a as usize], m.pos[b as usize]);
                let d: V3 = [0, 1, 2].map(|i| (p[i] - q[i]) * scale[i]);
                if dot(d, d) <= long * long {
                    return None;
                }
                Some(*mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let (a, b) = (a.min(b) as usize, a.max(b) as usize);
                    m.pos.push(mul(add(m.pos[a], m.pos[b]), 0.5));
                    if let (Some(x), Some(y)) = (m.nor.get(a), m.nor.get(b)) {
                        m.nor.push(norm(add(*x, *y)));
                    }
                    if let (Some(x), Some(y)) = (m.uv.get(a), m.uv.get(b)) {
                        m.uv.push([(x[0] + y[0]) * 0.5, (x[1] + y[1]) * 0.5]);
                    }
                    m.pos.len() as u32 - 1
                }))
            };
            let [a, b, c] = t;
            let cut = match (half(a, b), half(b, c), half(c, a)) {
                (None, None, None) => vec![t],
                (Some(x), None, None) => vec![[a, x, c], [x, b, c]],
                (None, Some(y), None) => vec![[a, b, y], [a, y, c]],
                (None, None, Some(z)) => vec![[a, b, z], [z, b, c]],
                (Some(x), Some(y), None) => vec![[x, b, y], [a, x, y], [a, y, c]],
                (None, Some(y), Some(z)) => vec![[z, y, c], [a, b, y], [a, y, z]],
                (Some(x), None, Some(z)) => vec![[a, x, z], [x, b, c], [x, c, z]],
                (Some(x), Some(y), Some(z)) => vec![[a, x, z], [x, b, y], [z, y, c], [x, y, z]],
            };
            mat.extend(std::iter::repeat_n(m.tri_mat.get(at).copied().unwrap_or(0), cut.len()));
            tri.extend(cut);
        }
        let done = tri.len() == m.tri.len();
        m.tri = tri;
        if !m.tri_mat.is_empty() {
            m.tri_mat = mat;
        }
        if done {
            break;
        }
    }
}

impl World {
    pub(super) fn shape_of(&self, who: &[usize], t: f64) -> Vec<Lit> {
        self.placed_raw(t, self.alone(t, false, &|k| who.contains(&k), None))
    }

    fn under(&self, p: &Press, t: f64) -> Option<Arc<Ground>> {
        let made = || ground(&self.shape_of(&p.who, t), p.axis, p.sign).map(Arc::new);
        if p.who.iter().all(|k| self.steady(&self.things[*k])) { p.base.get_or_init(made).clone() } else { made() }
    }

    fn apart(&self, p: &Press, t: f64) -> bool {
        let plain = |k: &usize| {
            let th = &self.things[*k];
            let grows = th.live.is_some() || th.shows.is_some() || th.sea.is_some() || th.flame.is_some() || th.jets.is_some() || th.emit.is_some() || th.fur.is_some() || th.weave.is_some();
            let bends = th.rig.is_some() || th.figure.is_some() || th.wave.is_some() || th.sway.is_some() || th.flow.is_some() || th.bend.is_some() || th.palm.is_some();
            !grows && !bends
        };
        if !p.who.iter().chain(&p.by).all(plain) {
            return false;
        }
        let at = self.at_all(t);
        let body = |who: &[usize]| who.iter().flat_map(|k| self.corners(*k, t, &at)).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi): (V3, V3), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
        let (a, b) = (body(&p.who), body(&p.by));
        (0..3).any(|i| {
            let spare = 0.05 * (a.1[i] - a.0[i]).abs().max((b.1[i] - b.0[i]).abs());
            a.0[i] - b.1[i] > spare || b.0[i] - a.1[i] > spare
        })
    }

    fn met(&self, p: &Press, t: f64) -> Vec<f32> {
        self.under(p, t).map_or(vec![0.0; N * N], |g| {
            let by = self.shape_of(&p.by, t);
            let (mut front, mut rear) = (vec![f32::MIN; N * N], vec![f32::MAX; N * N]);
            lay(&by, p.axis, p.sign, g.lo, g.cell, &mut front, f32::max);
            lay(&by, p.axis, p.sign, g.lo, g.cell, &mut rear, f32::min);
            (0..N * N).map(|i| if front[i] > g.top[i] && rear[i] < g.back[i] { (front[i] - g.top[i]).min((g.back[i] - g.top[i]) * 0.88) } else { 0.0 }).collect()
        })
    }

    fn touch(&self, p: &Press, t: f64) -> Arc<Vec<f32>> {
        if let Some(f) = p.seen.lock().ok().and_then(|s| s.iter().find(|s| s.0 == t.to_bits()).map(|s| s.1.clone())) {
            return f;
        }
        let made = Arc::new(if self.apart(p, t) { vec![0.0; N * N] } else { self.met(p, t) });
        if let Ok(mut s) = p.seen.lock() {
            if s.len() >= 96 {
                s.remove(0);
            }
            s.push((t.to_bits(), made.clone()));
        }
        made
    }

    fn field(&self, p: &Press, t: f64) -> Option<Field> {
        let mut touch = self.touch(p, t).to_vec();
        let rest = 0.12 + 0.55 * p.soft as f64;
        let mut k = (t / TICK).floor();
        while k >= 0.0 && t - k * TICK < rest {
            let part = ((t - k * TICK) / rest) as f32;
            let left = 1.0 - smooth(0.0, 1.0, part);
            self.touch(p, k * TICK).iter().zip(&mut touch).for_each(|(a, b)| *b = b.max(a * left));
            k -= 1.0;
        }
        if touch.iter().all(|d| *d <= 0.0) {
            return None;
        }
        let g = self.under(p, t)?;
        let ends = [g.top.iter().copied().fold(f32::MAX, f32::min), g.back.iter().copied().fold(f32::MIN, f32::max)];
        for _ in 0..2 {
            let was = touch.clone();
            for y in 0..N {
                for x in 0..N {
                    let (n, sum) = near(x, y).fold((0, 0.0), |(n, s), k| (n + 1, s + was[k]));
                    touch[y * N + x] = was[y * N + x] * 0.5 + sum / n as f32 * 0.5;
                }
            }
        }
        let most = touch.iter().copied().fold(0.0, f32::max);
        if most <= 0.0 {
            return None;
        }
        let wide = (g.cell[0].max(g.cell[1])) * N as f32;
        let mut deep = settled(&touch, g.cell, wide * (0.03 + 0.24 * p.soft));
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let sunk = mean(&deep);
        let thick = g.top.iter().zip(&g.back).map(|(a, b)| b - a).sum::<f32>() / (N * N) as f32;
        deep.iter_mut().for_each(|d| *d -= 0.35 * sunk * (1.0 - *d / most).max(0.0));
        let mid = [0, 1].map(|c| g.lo[c] + g.cell[c] * N as f32 * 0.5);
        Some(Field { axis: p.axis, sign: p.sign, lo: g.lo, cell: g.cell, deep, ends, top: g.top.clone(), back: g.back.clone(), mid, wider: 0.45 * (sunk / thick.max(1e-5)).min(0.5) })
    }

    pub(super) fn fields(&self, who: usize, t: f64) -> Vec<Field> {
        self.presses.iter().filter(|p| p.who.contains(&who)).filter_map(|p| self.field(p, t)).collect()
    }

    pub(super) fn dented(&self, t: f64, out: &mut [Lit]) {
        for part in out.chunk_by_mut(|a, b| a.who == b.who).filter(|p| self.things[p[0].who].dent) {
            let who = part[0].who;
            let flat = self.things[who].flat;
            for f in self.fields(who, t) {
                part.iter_mut().for_each(|l| (0..3).for_each(|k| f.push(&mut l.p[k], (!flat).then_some(&mut l.n[k]))));
            }
            part.iter_mut().filter(|_| flat).for_each(|l| l.n = [faced(l.p, l.n[0]); 3]);
        }
    }

    pub(super) fn pressed(&mut self, asked: &[scraper::ElementRef], long: f64) -> Result<(), String> {
        const LIKE: &str = "<press on=\"#cushion\" by=\"#ball\"/>";
        for c in asked {
            let g = |k: &str| c.value().attr(k).map(str::trim);
            let find = |k: &str| -> Result<Vec<usize>, String> {
                let v = g(k).ok_or(format!("<press> needs {k}, the id of a thing in this world: {LIKE}"))?;
                let n = format!("#{}", v.trim_start_matches('#'));
                let named = || self.props.iter().filter(|p| p.named).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
                let p = self.props.iter().find(|p| p.named && p.name == n).ok_or_else(|| format!("<press> {k}=\"{v}\" is not in this world. It has {}", named()))?;
                let who: Vec<usize> = p.who.iter().copied().filter(|k| { let t = &self.things[*k]; t.emit.is_none() && t.flame.is_none() && t.sea.is_none() && !t.ground && !t.mesh.tri.is_empty() }).collect();
                if who.is_empty() { Err(format!("<press> {k}=\"{v}\" has no solid body. It works on mesh, thing, model, text and group")) } else { Ok(who) }
            };
            let (who, by) = (find("on")?, find("by")?);
            if who.iter().any(|k| by.contains(k)) {
                return Err(format!("<press> on and by are the same thing. on is what gives way, by is what presses into it: {LIKE}"));
            }
            if who.iter().any(|k| self.things[*k].fur.is_some()) {
                return Err("<press> does not work on a mesh with fur yet. Leave fur out".into());
            }
            let soft = g("soft").map_or(Ok(0.5), |v| v.parse::<f32>().ok().filter(|v| (0.0..=1.0).contains(v)).ok_or(format!("<press> soft=\"{v}\" is from 0 (a narrow dent that is gone at once: rubber) to 1 (a wide one that comes back slowly: a pillow). 0.5 is a cushion")))?;
            let way = g("way").map(|v| SIDES.iter().find(|s| s.0 == v).ok_or(format!("<press> way=\"{v}\" is where it presses to: down, up, left, right, front or back"))).transpose()?;
            let mut met = None;
            for i in 0..=(long / 0.04).ceil() as usize {
                let t = (i as f64 * 0.04).min(long);
                let at = self.at_all(t);
                let body = |who: &[usize]| who.iter().flat_map(|k| self.corners(*k, t, &at)).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi): (V3, V3), p| ([0, 1, 2].map(|i| lo[i].min(p[i])), [0, 1, 2].map(|i| hi[i].max(p[i]))));
                let (a, b) = (body(&who), body(&by));
                let lap = [0, 1, 2].map(|i| (a.1[i] - b.0[i]).min(b.1[i] - a.0[i]));
                if lap.iter().all(|l| *l > 0.0) {
                    let axis = (0..3).min_by(|x, y| lap[*x].total_cmp(&lap[*y])).unwrap_or(1);
                    met = Some((axis, if a.0[axis] + a.1[axis] >= b.0[axis] + b.1[axis] { 1.0 } else { -1.0 }));
                    break;
                }
            }
            let (axis, sign) = met.ok_or(format!("<press>: {} never touches {}, so nothing is pressed. Move it until it goes into it: how far it goes in is how deep the dent gets", g("by").unwrap_or(""), g("on").unwrap_or("")))?;
            let (axis, sign) = way.map_or((axis, sign), |w| (w.1, w.2));
            for k in &who {
                let t = &mut self.things[*k];
                let scale = [0, 1, 2].map(|i| t.scale[i].at(0.0) * t.size.as_ref().map_or(1.0, |s| s[i].at(0.0)));
                if !t.dent {
                    finer(&mut t.mesh, scale);
                }
                (t.dent, t.outer, t.grain, t.block) = (true, None, None, 0);
            }
            self.presses.push(Press { who, by, axis, sign, soft, seen: Mutex::new(vec![]), base: OnceLock::new() });
        }
        Ok(())
    }
}

pub fn faced(p: [V3; 3], was: V3) -> V3 {
    let n = norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
    if dot(n, was) < 0.0 { mul(n, -1.0) } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_touches_is_ever_called_far_apart() {
        let (mut quick, mut long) = (0, 0);
        let bodies: Vec<String> = ["box", "sphere", "cylinder", "cone", "torus", "capsule"].iter().flat_map(|s| ["", r#"turn="{40*t} 20 {30*t}""#, r#"round="0.1""#, r#"flat"#, r#"surface="wood""#, r#"scale="1 {1 + 0.5*sin(t*4)} 1""#].map(|a| format!(r##"<mesh id="by" shape="{s}" size="0.6 0.9 0.5" pos="0.2 {{1.9 - 1.4*abs(sin(t*2))}} 0" {a}></mesh>"##)))
            .chain([
                r##"<mesh id="by" shape="box" size="0.5 {0.5 + 0.9*abs(sin(t*2))} 0.5" pos="0 1.6 0"></mesh>"##.into(),
                r##"<mesh id="by" shape="limb" path="0.3 2.4 0, 0 {1.9 - 1.3*abs(sin(t*2))} 0" size="0.3" end="0.2 0.2 0.4"></mesh>"##.into(),
                r##"<group id="by" pos="0 {1.9 - 1.4*abs(sin(t*2))} 0" turn="0 0 {60*t}" scale="1.3"><mesh shape="box" size="0.4 0.9 0.4"></mesh><mesh shape="sphere" size="0.5" pos="0.5 0 0"></mesh></group>"##.into(),
            ]).collect();
        for body in &bodies {
            let page = scraper::Html::parse_fragment(&format!(r##"<world camera="0 2 8" look="0 1 0"><mesh id="on" shape="box" size="3 1 2" pos="0 0.5 0"></mesh>{}<press on="#on" by="#by"></press></world>"##, body));
            let e = page.root_element().descendants().filter_map(scraper::ElementRef::wrap).find(|e| e.value().name() == "world").unwrap();
            let w = super::super::read(e, std::path::Path::new("."), 3.0, (900, 600, 30.0), &[]).unwrap_or_else(|m| panic!("{body}: {m}"));
            let p = &w.presses[0];
            for k in 0..45 {
                let t = k as f64 / 15.0;
                if w.apart(p, t) {
                    quick += 1;
                    assert!(w.met(p, t).iter().all(|d| *d == 0.0), "{body} at {t}");
                } else {
                    long += 1;
                }
            }
        }
        assert!(quick > 200 && long > 400, "{quick} {long}");
    }
}
