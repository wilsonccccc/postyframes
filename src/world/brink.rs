use super::{V3, World, cross, dot, sub};

const GRID: usize = 24;
const REACH: f32 = 45.0;
const STEP: f64 = 0.5;
const SEAM: f64 = 1e-3;
pub const LEAST: f32 = 0.005;

fn meets(eye: V3, dir: V3, p: &[V3; 3]) -> bool {
    let wide = |v: V3| v.map(f64::from);
    let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let by = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let over = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let (eye, dir, first) = (wide(eye), wide(dir), wide(p[0]));
    let (a, b) = (less(wide(p[1]), first), less(wide(p[2]), first));
    let n = over(dir, b);
    let d = by(a, n);
    if d.abs() < 1e-12 {
        return false;
    }
    let s = less(eye, first);
    let u = by(s, n) / d;
    if !(-SEAM..=1.0 + SEAM).contains(&u) {
        return false;
    }
    let q = over(s, a);
    let v = by(dir, q) / d;
    v >= -SEAM && u + v <= 1.0 + SEAM && by(b, q) / d > 0.0
}

impl World {
    fn brink(&self, t: f64, w: usize, h: usize) -> f32 {
        let ground: Vec<bool> = self.things.iter().map(|x| x.ground).collect();
        let mut widest = (4.0, None);
        for tri in self.set_of(t, false, Some(&ground)).iter() {
            let n = cross(sub(tri.p[1], tri.p[0]), sub(tri.p[2], tri.p[0]));
            let area = dot(n, n).sqrt();
            if n[1].abs() > 0.98 * area && area > widest.0 {
                widest = (area, Some(tri.p[0][1]));
            }
        }
        let Some(low) = widest.1 else { return 0.0 };
        let v = self.view(t, w, h);
        let mut rays: Vec<(usize, V3)> = vec![];
        for i in 0..GRID * GRID {
            let [x, y] = [i % GRID, i / GRID].map(|k| (k as f32 + 0.5) / GRID as f32 * 2.0 - 1.0);
            let dir: V3 = std::array::from_fn(|c| v.fwd[c] + v.right[c] * x * v.aspect / v.f + v.up[c] * y / v.f);
            let far = (v.eye[1] - low) / -dir[1];
            if dir[1] < 0.0 && far > 0.0 && far * dir[0].hypot(dir[2]) < REACH {
                rays.push((i, dir));
            }
        }
        for first in [true, false] {
            if rays.is_empty() {
                break;
            }
            let pick: Vec<bool> = ground.iter().map(|g| *g == first).collect();
            let set = self.set_of(t, false, Some(&pick));
            for tri in set.iter() {
                rays.retain(|r| !meets(v.eye, r.1, &tri.p));
                if rays.is_empty() {
                    break;
                }
            }
        }
        let mut empty = [false; GRID * GRID];
        rays.iter().for_each(|r| empty[r.0] = true);
        let from_below: usize = (0..GRID).map(|x| (0..GRID).take_while(|y| empty[y * GRID + x]).count()).sum();
        from_below as f32 / (GRID * GRID) as f32
    }

    fn ends(&self, t: f64, view: &super::View) -> Option<(usize, usize, Vec<(V3, [f32; 2])>, [f32; 2])> {
        let at = self.at_all(t);
        let floor = |k: &usize| self.things[*k].ground && self.things[*k].kind == "plane" && self.things[*k].sea.is_none();
        let ends = |k: usize| {
            let c = self.corners(k, t, &at);
            [c[2], c[3], c[6], c[7]]
        };
        let wide = |p: &[V3; 4]| dot(sub(p[3], p[0]), sub(p[3], p[0]));
        let who = (0..self.things.len()).filter(floor).max_by(|a, b| wide(&ends(*a)).total_cmp(&wide(&ends(*b))))?;
        let point = |p: V3| {
            let d = sub(p, view.eye);
            let far = dot(d, view.fwd);
            (far > 0.05).then(|| [0.5 + dot(d, view.right) * view.f / view.aspect / far * 0.5, 0.5 - dot(d, view.up) * view.f / far * 0.5])
        };
        let ends = ends(who);
        let inside = |q: &[f32; 2]| q.iter().all(|c| (0.02..0.98).contains(c));
        let seen: Vec<(V3, [f32; 2])> = ends.iter().filter_map(|p| point(*p).filter(inside).map(|q| (*p, q))).collect();
        let near = |p: &V3| view.eye[1] - p[1] > 0.07 * (p[0] - view.eye[0]).hypot(p[2] - view.eye[2]);
        let mid = std::array::from_fn(|c| ends.iter().map(|p| p[c]).sum::<f32>() / 4.0);
        Some((who, seen.len(), seen.into_iter().filter(|(p, _)| near(p)).collect(), point(mid).unwrap_or([0.5, 1.0])))
    }

    pub fn corner(&self, long: f64, w: f64, h: f64) -> Option<(f64, f64, [f32; 2])> {
        let (tw, th) = (320, (320.0 * h / w.max(1.0)).round().max(8.0) as usize);
        let mut at_times = vec![];
        for i in 0..=(long / STEP) as usize {
            let t = (i as f64 * STEP).min(long - 0.02).max(0.0);
            let view = self.view(t, w as usize, h as usize);
            let Some((who, all, near, mid)) = self.ends(t, &view) else { continue };
            if all == 4 {
                return None;
            }
            if !near.is_empty() {
                at_times.push((t, view, who, near, mid));
            }
        }
        let every = at_times.len().div_ceil(6).max(1);
        at_times.into_iter().step_by(every).find_map(|(t, view, who, near, mid)| {
            let pick: Vec<bool> = (0..self.things.len()).map(|k| k != who).collect();
            let set = self.set_of(t, false, Some(&pick));
            let open: Vec<[f32; 2]> = near.iter().filter(|(p, _)| !set.iter().any(|tri| meets(view.eye, sub(*p, view.eye), &tri.p))).map(|(_, q)| *q).collect();
            if open.is_empty() {
                return None;
            }
            let px = self.sketch(t, tw, th);
            let at = |q: [f32; 2]| {
                let (x, y) = ((q[0] * tw as f32).clamp(0.0, tw as f32 - 1.0) as usize, (q[1] * th as f32).clamp(0.0, th as f32 - 1.0) as usize);
                px[(y * tw + x) * 4..][..4].to_vec()
            };
            open.into_iter().find(|q| {
                let d = [(mid[0] - q[0]) * tw as f32, (mid[1] - q[1]) * th as f32];
                let long = d[0].hypot(d[1]).max(1e-3);
                let by = [d[0] / long * 5.0 / tw as f32, d[1] / long * 5.0 / th as f32];
                let (a, b) = (at([q[0] + by[0], q[1] + by[1]]), at([q[0] - by[0], q[1] - by[1]]));
                (0..4).any(|c| a[c].abs_diff(b[c]) > 24)
            }).map(|q| (t, (t + STEP).min(long), q))
        })
    }

    pub fn brinks(&self, long: f64, w: f64, h: f64) -> Vec<(f64, f64, f32)> {
        let mut out: Vec<(f64, f64, f32)> = vec![];
        for i in 0..=(long / STEP) as usize {
            let t = (i as f64 * STEP).min(long - 0.02).max(0.0);
            let part = self.brink(t, w as usize, h as usize);
            if part < LEAST {
                continue;
            }
            match out.last_mut() {
                Some(l) if t - l.1 < STEP * 1.5 => (l.1, l.2) = (t, l.2.max(part)),
                _ => out.push((t, t, part)),
            }
        }
        out
    }
}
