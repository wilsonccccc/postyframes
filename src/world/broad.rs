use super::{Spin, V3, World, dot};
use rayon::prelude::*;

fn hull(mut p: Vec<[f32; 2]>) -> f32 {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let side = |list: &mut dyn Iterator<Item = [f32; 2]>| {
        let mut out: Vec<[f32; 2]> = vec![];
        for q in list {
            while let [.., a, b] = out[..] {
                if (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]) > 0.0 {
                    break;
                }
                out.pop();
            }
            out.push(q);
        }
        out.pop();
        out
    };
    let mut ring = side(&mut p.iter().copied());
    ring.extend(side(&mut p.iter().rev().copied()));
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f32>().abs() / 2.0
}

fn outer(p: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    let far = |d: [f32; 2]| p.iter().copied().max_by(|a, b| (a[0] * d[0] + a[1] * d[1]).total_cmp(&(b[0] * d[0] + b[1] * d[1])));
    let Some(ring) = [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [-1.0, 1.0], [-1.0, 0.0], [-1.0, -1.0], [0.0, -1.0], [1.0, -1.0]].into_iter().map(far).collect::<Option<Vec<_>>>() else { return p };
    let span = (ring[0][0] - ring[4][0]).max(ring[2][1] - ring[6][1]);
    let edges: Vec<([f32; 2], [f32; 2])> = (0..8).map(|i| (ring[i], ring[(i + 1) % 8])).filter(|(a, b)| a != b).map(|(a, b)| (a, [b[0] - a[0], b[1] - a[1]])).collect();
    let deep = span * span * 1e-4;
    p.into_iter().filter(|q| !edges.iter().all(|(a, d)| d[0] * (q[1] - a[1]) - d[1] * (q[0] - a[0]) > deep)).collect()
}

fn once(mut p: Vec<V3>) -> Vec<V3> {
    p.sort_unstable_by_key(|v| v.map(f32::to_bits));
    p.dedup_by_key(|v| v.map(f32::to_bits));
    p
}

impl World {
    pub fn shown(&self, id: &str, t: f64, w: usize, h: usize) -> Option<[f32; 4]> {
        let i = self.props.iter().position(|p| p.name.trim_start_matches('#') == id)?;
        self.spots(t, w, h).get(i).copied()
    }

    pub fn seen_from(&self, id: &str, times: &[f64]) -> Option<Vec<f32>> {
        let who = &self.props.iter().find(|p| p.name.trim_start_matches('#') == id)?.who;
        let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k)).collect();
        Some(times.iter().map(|t| {
            let (low, high) = self.set_of(*t, true, Some(&pick)).iter().flat_map(|l| l.p).fold(([f32::MAX; 3], [f32::MIN; 3]), |(a, b), p| (std::array::from_fn(|i| a[i].min(p[i])), std::array::from_fn(|i| b[i].max(p[i]))));
            let eye = self.view(*t, 1000, 1000).eye;
            (eye[0] - (low[0] + high[0]) / 2.0).atan2(eye[2] - (low[2] + high[2]) / 2.0).to_degrees()
        }).collect())
    }

    pub fn sides(&self, id: &str, times: &[f64], ways: usize, by: impl Fn(usize, f64) -> f32 + Sync) -> Option<Vec<Vec<f32>>> {
        let who = &self.props.iter().find(|p| p.name.trim_start_matches('#') == id)?.who;
        let pick: Vec<bool> = (0..self.things.len()).map(|k| who.contains(&k)).collect();
        let seen = times.iter().map(|t| {
            let v = self.view(*t, 1000, 1000);
            let points = once(self.set_of(*t, true, Some(&pick)).iter().flat_map(|l| l.p).collect());
            (0..ways).into_par_iter().map(|k| {
                let spin = Spin::new([0.0, by(k, *t), 0.0]);
                hull(outer(points.iter().map(|p| spin.turn(*p)).map(|p| [dot(p, v.right), dot(p, v.up)]).collect()))
            }).collect()
        });
        Some(seen.collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quick_way_to_a_width_gives_the_very_same_number() {
        let mut seed = 7u32;
        let mut dice = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.0
        };
        for n in [0usize, 1, 2, 3, 4, 9, 60, 900] {
            for kind in 0..5 {
                let one: Vec<V3> = (0..n).map(|i| match kind {
                    0 => [dice() * 4.0 - 2.0, dice(), dice() * 2.0],
                    1 => [(i % 5) as f32, (i / 5 % 4) as f32, (i % 3) as f32],
                    2 => [dice() * 0.0001, dice() * 3.0, 0.0],
                    3 => { let (s, c) = (i as f32 * 0.7).sin_cos(); [s, c, dice()] }
                    _ => [i as f32 * 0.1, i as f32 * 0.1, 0.0],
                }).collect();
                let all: Vec<V3> = one.iter().chain(&one).chain(one.iter().step_by(3)).copied().collect();
                for turn in [0.0f32, 33.0, 90.0, -141.0] {
                    let flat = |p: &[V3]| p.iter().map(|q| super::super::turned(*q, [0.0, turn, 0.0])).map(|q| [q[0] * 0.8 + q[2] * 0.6, q[1]]).collect::<Vec<[f32; 2]>>();
                    assert_eq!(hull(flat(&all)).to_bits(), hull(outer(flat(&once(all.clone())))).to_bits(), "{n} {kind} {turn}");
                }
            }
        }
    }
}
