use super::{Lamp, Num, World, lin};

const STEP: f64 = 0.1;
const WIDE: usize = 320;
pub const LEAST: f32 = 0.01;
const CLEARLY: f32 = 1.25;
const GONE: f32 = 0.001;
const BEAD: f32 = 0.2;
const SEVERAL: usize = 3;
const SHEET: (f32, f32, f32) = (0.05, 0.4, 0.22);
const COLOURS: f32 = 0.06;

thread_local! {
    pub static OFF: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
    pub static AIR: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

pub struct Lit {
    pub name: String,
    pub at: f64,
    pub part: f32,
    pub times: f32,
    pub place: &'static str,
    pub power: f32,
}

impl Lit {
    pub fn tell(&self, from: f64) -> String {
        if self.part < LEAST {
            return format!("{} at {:.1} s: hardly seen, only {:.1}% of the picture gets clearly brighter. If it is meant to be seen: about three times as strong (it gives {:.1} now), the place around it darker (<world light=\"night\"/>, or sunlight=\"#7d92c8\" sky=\"#3a4a78\"), or what it falls on brought into the picture", self.name, from + self.at, self.part * 100.0, self.power);
        }
        format!("{} at {:.1} s: {:.0}% of the picture gets clearly brighter ({}), there {:.1} times as bright as without it", self.name, from + self.at, (self.part * 100.0).max(1.0), self.place, self.times)
    }
}

pub struct Beads {
    pub at: f64,
    pub many: usize,
    pub wide: f32,
    pub part: f32,
    pub who: String,
}

pub struct Sheet {
    pub at: f64,
    pub part: f32,
    pub veil: f32,
    pub share: f32,
    pub beam: Option<f32>,
}

impl World {
    pub fn sheet(&self, long: f64, w: f64, h: f64) -> Option<Sheet> {
        let seen = |k: usize, t: f64| self.lamps[k].cone.as_ref().map_or(0.0, |c| c.2.at(t).max(0.0) * self.burns(k, t));
        let strong = |t: f64| (0..self.lamps.len()).map(|k| seen(k, t)).fold(0.0, f32::max);
        let (w, h) = (WIDE, ((WIDE as f64 * h / w.max(1.0)) as usize).clamp(80, 640));
        let veil = |t: f64, off: &[u8], k: f32| {
            AIR.set(k);
            let on = self.frame(t, w, h);
            AIR.set(1.0);
            let mut more: Vec<f32> = on.chunks_exact(4).zip(off.chunks_exact(4)).map(|(a, b)| (0..3).map(|c| a[c] as f32 - b[c] as f32).sum::<f32>() / 765.0).filter(|d| *d > 0.02).collect();
            more.sort_by(f32::total_cmp);
            (more.len() as f32 / (w * h) as f32, more.get(more.len() * 3 / 4).copied().unwrap_or(0.0))
        };
        let (t, off, part, thick) = [0.15, 0.4, 0.65, 0.9].iter().map(|k| k * long).filter(|t| strong(*t) > 0.0).map(|t| {
            AIR.set(0.0);
            let off = self.frame(t, w, h);
            AIR.set(1.0);
            let (part, thick) = veil(t, &off, 1.0);
            (t, off, part, thick)
        }).max_by(|a, b| (a.2.min(0.1) * a.3).total_cmp(&(b.2.min(0.1) * b.3)))?;
        if part < SHEET.0 || thick < SHEET.1 {
            return None;
        }
        let share = (1..12).map(|k| 0.8f32.powi(k)).find(|k| veil(t, &off, *k).1 <= SHEET.2).unwrap_or(0.07);
        let all: Vec<f32> = (0..self.lamps.len()).filter(|k| seen(*k, t) > 0.0).filter_map(|k| self.lamps[k].cone.as_ref().map(|c| c.2.at(t))).collect();
        Some(Sheet { at: t, part, veil: thick, share, beam: all.first().copied().filter(|_| all.len() == 1) })
    }

    pub(super) fn there(&self, l: &Lamp, t: f64) -> f32 {
        let Some(body) = &l.body else { return 1.0 };
        let most = |v: &[Num]| v.iter().map(|x| match x {
            Num::Still(v) if *v != 0.0 => 1.0,
            x => x.at(t).abs(),
        }).fold(0.0, f32::max);
        (l.inside.iter().fold(most(&body.scale), |k, g| k * most(&self.groups[*g].scale)) / GONE).clamp(0.0, 1.0)
    }

    pub fn beads(&self, long: f64, w: f64, h: f64) -> Option<Beads> {
        let all: Vec<(usize, usize, f32)> = self.lamps.iter().enumerate().filter_map(|(k, l)| l.body.as_ref().filter(|b| b.wide < BEAD).map(|b| (k, b.who, b.wide))).collect();
        if all.len() < SEVERAL {
            return None;
        }
        let burn = |t: f64| all.iter().map(|b| self.burns(b.0, t)).collect::<Vec<_>>();
        let at = (0..(long / STEP) as usize).map(|i| i as f64 * STEP).map(|t| (t, burn(t).iter().sum::<f32>())).fold((0.0, 0.0), |m, x| if x.1 > m.1 + 1e-4 { x } else { m }).0;
        let lit: Vec<(usize, usize, f32)> = all.iter().zip(burn(at)).filter(|(_, p)| *p > 0.2).map(|(b, _)| *b).collect();
        if lit.len() < SEVERAL {
            return None;
        }
        let (w, h) = (WIDE, ((WIDE as f64 * h / w.max(1.0)) as usize).clamp(80, 640));
        let on = self.frame(at, w, h);
        OFF.set(lit.iter().map(|b| b.0).collect());
        let off = self.frame(at, w, h);
        OFF.set(vec![]);
        let part = on.chunks_exact(4).zip(off.chunks_exact(4)).filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 12)).count() as f32 / (w * h) as f32;
        (part >= COLOURS).then(|| Beads { at, many: lit.len(), wide: lit.iter().map(|b| b.2).fold(0.0, f32::max), part, who: self.told(&[lit[0].1], false) })
    }

    fn burns(&self, k: usize, t: f64) -> f32 {
        let l = &self.lamps[k];
        if l.show.is_some_and(|(a, b)| t < a || t >= b) {
            return 0.0;
        }
        l.inside.iter().fold(l.power.at(t).max(0.0) * l.grow.at(t).clamp(0.0, 1.5) * self.there(l, t), |v, g| {
            let g = &self.groups[*g];
            v * if g.show.is_some_and(|(a, b)| t < a || t >= b) { 0.0 } else { g.fade.at(t).clamp(0.0, 1.0) }
        })
    }

    fn goes_on(&self, k: usize, long: f64) -> Option<f64> {
        let v: Vec<f32> = (0..(long / STEP) as usize).map(|i| self.burns(k, i as f64 * STEP)).collect();
        let most = v.iter().copied().fold(0.0, f32::max);
        let dark = v.iter().position(|x| *x <= most * 0.05).filter(|_| most > 0.0)?;
        (dark..v.len()).find(|i| v[*i] >= most * 0.85).map(|i| i as f64 * STEP)
    }

    pub fn lit(&self, long: f64, w: f64, h: f64) -> Vec<Lit> {
        let mut sets: Vec<(String, f64, Vec<usize>)> = vec![];
        for k in 0..self.lamps.len() {
            let Some(at) = self.goes_on(k, long) else { continue };
            let name = self.lamps[k].inside.iter().find_map(|g| self.groups[*g].id.clone()).map_or("a <light>".to_string(), |n| format!("#{n}"));
            match sets.iter_mut().find(|s| (s.1 - at).abs() < 0.35) {
                Some(s) => {
                    s.1 = s.1.max(at);
                    s.2.push(k);
                    if !s.0.starts_with('#') || name.starts_with('#') && s.0.starts_with(name.as_str()) {
                        s.0 = name;
                    }
                }
                None => sets.push((name, at, vec![k])),
            }
        }
        let (w, h) = (WIDE, ((WIDE as f64 * h / w.max(1.0)) as usize).clamp(80, 640));
        sets.into_iter().take(6).filter_map(|(name, at, all)| [0.1, 1.0, 2.0].iter().filter(|d| at + **d < long).map(|d| self.pool_of(&name, at, at + d, &all, w, h)).scan(false, |done, l| {
            if *done {
                return None;
            }
            *done = l.part >= LEAST;
            Some(l)
        }).max_by(|a, b| a.part.total_cmp(&b.part))).collect()
    }

    fn pool_of(&self, name: &str, at: f64, t: f64, all: &[usize], w: usize, h: usize) -> Lit {
        let light = |px: &[u8]| -> Vec<f32> { px.chunks_exact(4).map(|p| 0.2126 * lin(p[0] as f32 / 255.0) + 0.7152 * lin(p[1] as f32 / 255.0) + 0.0722 * lin(p[2] as f32 / 255.0)).collect() };
        let power = all.iter().map(|k| self.burns(*k, t)).fold(0.0, f32::max);
        let on = light(&self.frame(t, w, h));
        OFF.set(all.to_vec());
        let off = light(&self.frame(t, w, h));
        OFF.set(vec![]);
        let mut more: Vec<(usize, f32)> = on.iter().zip(&off).enumerate().filter(|(_, (a, b))| **a - **b > 0.01).map(|(i, (a, b))| (i, (a + 0.005) / (b + 0.005))).filter(|x| x.1 > CLEARLY).collect();
        let n = more.len().max(1) as f32;
        let (x, y) = more.iter().fold((0.0, 0.0), |s, (i, _)| (s.0 + (i % w) as f32 / w as f32 / n, s.1 + (i / w) as f32 / h as f32 / n));
        more.sort_by(|a, b| a.1.total_cmp(&b.1));
        let place = match (x, y) {
            (x, y) if y < 0.38 => if x < 0.38 { "top left" } else if x > 0.62 { "top right" } else { "top" },
            (x, y) if y > 0.62 => if x < 0.38 { "bottom left" } else if x > 0.62 { "bottom right" } else { "bottom" },
            (x, _) => if x < 0.38 { "left" } else if x > 0.62 { "right" } else { "middle" },
        };
        Lit { name: name.to_string(), at, part: more.len() as f32 / (w * h) as f32, times: more.get(more.len() / 2).map_or(1.0, |m| m.1), place, power }
    }
}
