use vello_cpu::Pixmap;
use vello_cpu::color::PremulRgba8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Turn {
    Punch,
    Rush,
    Sheet,
    Through,
    Sweep,
    Shine,
    Melt,
    Leak,
    Warp,
    Spin,
    Doors,
    Slices,
    Cube,
    Bend,
    Ink,
    Liquid,
    Burn,
    Page,
    Tear,
    Shatter,
}

use Turn::*;

pub const ALL: [(&str, Turn, f64); 20] = [("punch", Punch, 0.35), ("rush", Rush, 0.6), ("sheet", Sheet, 0.6), ("through", Through, 0.9), ("sweep", Sweep, 0.7), ("shine", Shine, 0.8), ("melt", Melt, 0.8), ("leak", Leak, 0.9), ("warp", Warp, 0.6), ("spin", Spin, 0.6), ("doors", Doors, 0.8), ("slices", Slices, 0.7), ("cube", Cube, 0.8), ("bend", Bend, 0.7), ("ink", Ink, 1.0), ("liquid", Liquid, 1.0), ("burn", Burn, 1.1), ("page", Page, 0.9), ("tear", Tear, 0.9), ("shatter", Shatter, 1.0)];

pub fn named(word: &str) -> Option<(Turn, f64)> {
    ALL.iter().find(|a| a.0 == word).map(|a| (a.1, a.2))
}

impl Turn {
    pub fn way(self) -> Option<(f64, f64)> {
        match self {
            Sweep | Shine | Leak => Some((1.0, 0.0)),
            Warp | Doors | Slices | Cube | Page => Some((-1.0, 0.0)),
            Sheet | Bend | Liquid => Some((0.0, -1.0)),
            _ => None,
        }
    }

    pub fn placed(self) -> bool {
        matches!(self, Punch | Rush | Spin | Ink | Shatter)
    }

    pub fn over(self) -> bool {
        matches!(self, Melt | Burn | Page | Tear | Shatter)
    }
}

#[derive(Clone, Copy)]
pub struct Step {
    pub turn: Turn,
    pub old: bool,
    pub p: f32,
    pub way: (f32, f32),
    pub spot: (f32, f32),
    pub seed: f32,
}

impl Step {
    pub fn key(&self) -> [f64; 9] {
        [19.0, self.turn as u8 as f64, self.old as u8 as f64, self.p as f64, self.way.0 as f64, self.way.1 as f64, self.spot.0 as f64, self.spot.1 as f64, self.seed as f64]
    }
}

type C = [f32; 4];

fn curve(x1: f64, y1: f64, x2: f64, y2: f64, p: f32) -> f32 {
    crate::style::Ease::Bezier(x1, y1, x2, y2).at(p.clamp(0.0, 1.0) as f64) as f32
}

pub fn io(p: f32) -> f32 {
    curve(0.6, 0.0, 0.1, 1.0, p)
}

fn soft(p: f32) -> f32 {
    curve(0.45, 0.0, 0.55, 1.0, p)
}

pub fn out(p: f32) -> f32 {
    curve(0.16, 1.0, 0.3, 1.0, p)
}

fn inward(p: f32) -> f32 {
    curve(0.7, 0.0, 0.84, 0.0, p)
}

fn speed(p: f32) -> f32 {
    let at = |p: f32| (io(p + 0.01) - io(p - 0.01)) / 0.02;
    static MOST: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    at(p) / MOST.get_or_init(|| (1..100).map(|i| at(i as f32 / 100.0)).fold(0.0, f32::max))
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bell(x: f32) -> f32 {
    (-x * x).exp()
}

fn grain(x: i32, y: i32, seed: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (seed as u32).wrapping_mul(0xC2B2_AE3D);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    ((n ^ (n >> 15)) & 0xFF_FFFF) as f32 / 16_777_215.0
}

fn cloud(x: f32, y: f32, seed: i32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (fx, fy) = (x - i, y - j);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (i as i32, j as i32);
    let g = |a: i32, b: i32| grain(i + a, j + b, seed);
    (g(0, 0) * (1.0 - sx) + g(1, 0) * sx) * (1.0 - sy) + (g(0, 1) * (1.0 - sx) + g(1, 1) * sx) * sy
}

fn clouds(x: f32, y: f32, seed: i32, deep: i32) -> f32 {
    let (mut sum, mut a, mut all) = (0.0, 0.5, 0.0);
    for k in 0..deep {
        let z = (1 << k) as f32;
        sum += a * cloud(x * z + 17.3 * k as f32, y * z + 31.7 * k as f32, seed + k * 7);
        all += a;
        a *= 0.5;
    }
    sum / all
}

fn mul(c: C, k: f32) -> C {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

fn part(c: C, k: f32) -> C {
    c.map(|v| v * k)
}

fn lit(c: C, l: [f32; 3]) -> C {
    std::array::from_fn(|i| if i < 3 { let l = l[i].clamp(0.0, 1.0); c[i] + l * (c[3] - c[i]).max(0.0) } else { c[3] })
}

fn white(c: C, l: f32) -> C {
    lit(c, [l; 3])
}

fn over(top: C, back: C) -> C {
    std::array::from_fn(|i| top[i] + back[i] * (1.0 - top[3]))
}

fn mix(a: C, b: C, k: f32) -> C {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

fn shade(k: f32) -> C {
    [0.0, 0.0, 0.0, k.clamp(0.0, 1.0)]
}

fn glow(l: [f32; 3]) -> C {
    let l = l.map(|v| v.clamp(0.0, 1.0));
    [l[0], l[1], l[2], l[0].max(l[1]).max(l[2])]
}

struct Page2<'a> {
    data: &'a [PremulRgba8],
    size: (usize, usize),
    w: f32,
    h: f32,
    swap: bool,
    flip: (bool, bool),
}

impl Page2<'_> {
    fn raw(&self, x: f32, y: f32) -> C {
        let (w, h) = self.size;
        let (x, y) = (x.clamp(0.0, w as f32 - 1.0), y.clamp(0.0, h as f32 - 1.0));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (i1, j1) = ((i + 1).min(w - 1), (j + 1).min(h - 1));
        let g = |i: usize, j: usize| {
            let c = self.data[j * w + i];
            [c.r as f32, c.g as f32, c.b as f32, c.a as f32]
        };
        let (a, b, c, d) = (g(i, j), g(i1, j), g(i, j1), g(i1, j1));
        std::array::from_fn(|k| ((a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy) / 255.0)
    }

    fn turned(&self, u: f32, v: f32) -> (f32, f32) {
        let (a, b) = if self.swap { (v, u) } else { (u, v) };
        (if self.flip.0 { 1.0 - a } else { a }, if self.flip.1 { 1.0 - b } else { b })
    }

    fn at(&self, u: f32, v: f32) -> C {
        let (a, b) = self.turned(u, v);
        self.raw(a * self.size.0 as f32 - 0.5, b * self.size.1 as f32 - 0.5)
    }

    fn mirror(&self, u: f32, v: f32) -> C {
        let m = |x: f32| 1.0 - (1.0 - x.rem_euclid(2.0)).abs();
        self.at(m(u), m(v))
    }

    fn inside(&self, u: f32, v: f32) -> f32 {
        ((u.min(1.0 - u) * self.w).min(v.min(1.0 - v) * self.h) + 0.5).clamp(0.0, 1.0)
    }
}

struct Field {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Field {
    fn new(w: usize, h: usize, f: impl Fn(f32, f32) -> f32) -> Field {
        Field { w, h, v: (0..w * h).map(|i| f(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32)).collect() }
    }

    fn eased(mut self, times: usize) -> Field {
        for _ in 0..times {
            let g = |i: i32, j: i32| self.v[j.clamp(0, self.h as i32 - 1) as usize * self.w + i.clamp(0, self.w as i32 - 1) as usize];
            let v = (0..self.w * self.h)
                .map(|n| {
                    let (i, j) = ((n % self.w) as i32, (n / self.w) as i32);
                    (4.0 * g(i, j) + 2.0 * (g(i - 1, j) + g(i + 1, j) + g(i, j - 1) + g(i, j + 1)) + g(i - 1, j - 1) + g(i + 1, j - 1) + g(i - 1, j + 1) + g(i + 1, j + 1)) / 16.0
                })
                .collect();
            self.v = v;
        }
        self
    }

    fn at(&self, u: f32, v: f32) -> f32 {
        let (x, y) = ((u * self.w as f32 - 0.5).clamp(0.0, self.w as f32 - 1.0), (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let g = |i: usize, j: usize| self.v[j.min(self.h - 1) * self.w + i.min(self.w - 1)];
        (g(i, j) * (1.0 - fx) + g(i + 1, j) * fx) * (1.0 - fy) + (g(i, j + 1) * (1.0 - fx) + g(i + 1, j + 1) * fx) * fy
    }
}

pub fn draw(src: &Pixmap, s: &Step) -> Pixmap {
    let size = (src.width() as usize, src.height() as usize);
    let natural = s.turn.way().unwrap_or((1.0, 0.0));
    let (n, w) = ((natural.0 as f32, natural.1 as f32), if s.turn.way().is_some() { s.way } else { (natural.0 as f32, natural.1 as f32) });
    let swap = (n.0 == 0.0) != (w.0 == 0.0);
    let turned = if swap { (n.1, n.0) } else { n };
    let flip = (turned.0 * w.0 < 0.0, turned.1 * w.1 < 0.0);
    let page = Page2 { data: src.data(), size, w: if swap { size.1 } else { size.0 } as f32, h: if swap { size.0 } else { size.1 } as f32, swap, flip };
    let mut to = Pixmap::new(size.0 as u16, size.1 as u16);
    if s.turn == Shatter && s.old && s.p >= CRACKED {
        fly(&page, s, to.data_mut());
    } else {
        let pixel = kernel(&page, s);
        to.data_mut().chunks_mut(size.0).enumerate().for_each(|(row, line)| {
            for (col, o) in line.iter_mut().enumerate() {
                let (a, b) = ((col as f32 + 0.5) / size.0 as f32, (row as f32 + 0.5) / size.1 as f32);
                let (a, b) = (if flip.0 { 1.0 - a } else { a }, if flip.1 { 1.0 - b } else { b });
                let (u, v) = if swap { (b, a) } else { (a, b) };
                *o = packed(pixel(u, v));
            }
        });
    }
    to.recompute_may_have_transparency();
    to
}

fn packed(c: C) -> PremulRgba8 {
    let a = c[3].clamp(0.0, 1.0);
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    PremulRgba8 { r: q(c[0]), g: q(c[1]), b: q(c[2]), a: q(a) }
}

struct Half {
    w: usize,
    h: usize,
    v: Vec<C>,
}

impl Half {
    fn new(g: &Page2, f: impl Fn(f32, f32) -> C) -> Half {
        let (w, h) = ((g.w as usize).div_ceil(2), (g.h as usize).div_ceil(2));
        Half { w, h, v: (0..w * h).map(|i| f(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32)).collect() }
    }

    fn at(&self, u: f32, v: f32) -> C {
        let (x, y) = ((u * self.w as f32 - 0.5).clamp(0.0, self.w as f32 - 1.0), (v * self.h as f32 - 0.5).clamp(0.0, self.h as f32 - 1.0));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let g = |i: usize, j: usize| &self.v[j.min(self.h - 1) * self.w + i.min(self.w - 1)];
        let (a, b, c, d) = (g(i, j), g(i + 1, j), g(i, j + 1), g(i + 1, j + 1));
        std::array::from_fn(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
    }
}

fn folded(x: f32) -> f32 {
    if (0.0..=1.0).contains(&x) { x } else { 1.0 - (1.0 - x.rem_euclid(2.0)).abs() }
}

fn streaked<'a>(g: &'a Page2<'a>, reach: impl Fn(f32, f32) -> f32 + 'a, path: impl Fn(f32, f32, f32) -> (f32, f32) + 'a, tip: f32) -> impl Fn(f32, f32) -> C + 'a {
    let along = move |u: f32, v: f32, n: i32, take: &dyn Fn(f32, f32) -> C| {
        let (mut sum, mut all) = ([0.0; 4], 0.0);
        for i in 0..n {
            let f = if n == 1 { 0.0 } else { (i as f32 + 0.5) / n as f32 - 0.5 };
            let q = 1.0 - f.abs() * tip;
            let (x, y) = path(u, v, f);
            let c = take(folded(x), folded(y));
            sum = std::array::from_fn(|k| sum[k] + c[k] * q);
            all += q;
        }
        sum.map(|v| v / all)
    };
    let far = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().map(|c| reach(c.0, c.1)).fold(0.0, f32::max);
    let wide = (far > 6.0).then(|| {
        let half = Half::new(g, |u, v| g.at(u, v));
        Half::new(g, |u, v| along(u, v, ((reach(u, v) / 4.0) as i32 + 1).clamp(2, 40), &|x, y| half.at(x, y)))
    });
    move |u, v| {
        let long = reach(u, v);
        let k = wide.as_ref().map_or(0.0, |_| ss(6.0, 14.0, long));
        let sharp = |u, v| along(u, v, ((long / 2.5) as i32).clamp(1, 6), &|x, y| g.at(x, y));
        match &wide {
            Some(w) if k >= 1.0 => w.at(u, v),
            Some(w) if k > 0.0 => mix(sharp(u, v), w.at(u, v), k),
            _ => sharp(u, v),
        }
    }
}

fn zoomed<'a>(g: &'a Page2<'a>, c: (f32, f32), s: f32, k: f32) -> impl Fn(f32, f32) -> C + 'a {
    let reach = move |u: f32, v: f32| ((u - c.0) * g.w).hypot((v - c.1) * g.h) * k / s;
    let path = move |u: f32, v: f32, f: f32| {
        let z = 1.0 / (s * (1.0 + k * f));
        (c.0 + (u - c.0) * z, c.1 + (v - c.1) * z)
    };
    streaked(g, reach, path, 1.2)
}

fn slid(g: &Page2, u: f32, v: f32, long: f32, mirror: bool) -> C {
    let n = ((long * g.w / 2.5) as i32).clamp(1, 24);
    let mut sum = [0.0; 4];
    for i in 0..n {
        let f = if n == 1 { 0.0 } else { (i as f32 / (n - 1) as f32 - 0.5) * long };
        let p = if mirror { g.mirror(u + f, v) } else { g.at(u + f, v) };
        sum = std::array::from_fn(|i| sum[i] + p[i]);
    }
    sum.map(|v| v / n as f32)
}

type Pixel<'a> = Box<dyn Fn(f32, f32) -> C + 'a>;

fn kernel<'a>(g: &'a Page2<'a>, s: &'a Step) -> Pixel<'a> {
    let (p, old, r) = (s.p.clamp(0.0, 1.0), s.old, g.w / g.h);
    let seed = s.seed as i32 * 101 + 7;
    let arch = (std::f32::consts::PI * p).sin();
    match s.turn {
        Punch | Sheet | Through => Box::new(move |u, v| g.at(u, v)),
        Rush => {
            let (e, sp) = (io(p), speed(p));
            let (k, m) = (0.55 * sp, ss(0.35, 0.65, e));
            let seen = if old { zoomed(g, s.spot, 1.0 + 1.6 * e * e, k) } else { zoomed(g, (0.5, 0.5), 1.0 - 0.35 * (1.0 - e), k) };
            Box::new(move |u, v| {
                let c = if old { seen(u, v) } else { part(seen(u, v), m) };
                std::array::from_fn(|i| if i < 3 { (c[i] * (1.0 + 0.08 * sp)).min(c[3]) } else { c[3] })
            })
        }
        Sweep => {
            let e = soft(p);
            let (sn, cs) = 18f32.to_radians().sin_cos();
            let soft = 0.16;
            Box::new(move |u, v| {
                if old {
                    return g.at(u - 0.05 * e, v);
                }
                let d = (u * r * cs + v * sn) / (r * cs + sn);
                part(g.at(u + 0.05 * (1.0 - e), v), 1.0 - ss(-soft, soft, d - (-soft + (1.0 + 2.0 * soft) * e)))
            })
        }
        Shine => {
            let z = -0.35 + 1.7 * soft(p);
            let (sn, cs) = 20f32.to_radians().sin_cos();
            Box::new(move |u, v| {
                let x = (u * r * cs + v * sn) / (r * cs + sn) - z;
                let l = 0.95 * bell(x / 0.022) + 0.42 * bell(x / 0.13) + 0.3 * bell((x + 0.12) / 0.012);
                let c = lit(g.at(u, v), [l, l * 0.95, l * 0.85]);
                if old { c } else { part(c, 1.0 - ss(-0.006, 0.006, x)) }
            })
        }
        Melt => {
            if !old {
                return Box::new(move |u, v| g.at(u, v));
            }
            let small = 72;
            let tall = ((small as f32 / r) as usize).clamp(8, 400);
            let luma = Field::new(small, tall, |u, v| {
                let c = g.at(u, v);
                0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
            }).eased(3);
            let (lo, hi) = luma.v.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
            let line = 1.25 - 1.5 * soft(p);
            Box::new(move |u, v| {
                let l = 0.72 * (luma.at(u, v) - lo) / (hi - lo + 1e-3) + 0.28 * clouds(u * 4.0, v * 4.0 / r, seed, 4);
                let m = ss(line - 0.22, line + 0.22, l);
                let glow = 0.5 * m * (1.0 - m) * arch;
                let c = part(g.at(u, v), (1.0 - m) * (1.0 - glow));
                [c[0] + glow, c[1] + glow, c[2] + glow, c[3] + glow]
            })
        }
        Leak => {
            let k = arch.max(0.0).powf(1.3);
            let m = ss(0.4, 0.6, p);
            let spots = [(-0.3 + 1.5 * p, 0.25, 0.55, 0.7, [1.0, 0.42, 0.08]), (-0.5 + 1.7 * p, 0.8, 0.6, 0.55, [0.9, 0.144, 0.198]), (-0.1 + 1.3 * p, 0.5, 0.3, 0.45, [1.0, 0.8, 0.42])];
            Box::new(move |u, v| {
                let f = (0.75 + 0.5 * (clouds(u * 2.0 + p, v * 2.0, seed, 4) - 0.5)) * k;
                let c = spots.iter().fold(g.at(u, v), |c, (x, y, rx, ry, t)| {
                    let l = bell((u - x) / rx) * bell((v - y) / ry) * f;
                    lit(c, t.map(|t| t * l))
                });
                if old { c } else { part(c, m) }
            })
        }
        Warp => {
            let (e, long) = (io(p), 0.08 * speed(p));
            Box::new(move |u, v| {
                let m = ss(0.0, 1.0, (2.0 * e + (1.0 - u) - 1.0).clamp(0.0, 1.0));
                let k = if old { 1.0 - m } else { m };
                let c = slid(g, 0.5 + (u - 0.5) * k, 0.5 + (v - 0.5) * k, long, true);
                if old { c } else { part(c, m) }
            })
        }
        Spin => {
            let e = io(p);
            let z = 1.0 + 0.45 * (std::f32::consts::PI * e).sin();
            let turn = std::f32::consts::PI * 0.55 * if old { e } else { e - 1.0 };
            let wide = 0.6 * speed(p);
            let m = ss(0.42, 0.58, e);
            let reach = move |u: f32, v: f32| ((u - s.spot.0) * r).hypot(v - s.spot.1) * g.h * wide;
            let path = move |u: f32, v: f32, f: f32| {
                let (x, y) = ((u - s.spot.0) * r, v - s.spot.1);
                let (sn, cs) = (turn + f * wide).sin_cos();
                ((x * cs + y * sn) / z / r + s.spot.0, (y * cs - x * sn) / z + s.spot.1)
            };
            let seen = streaked(g, reach, path, 0.0);
            Box::new(move |u, v| if old { seen(u, v) } else { part(seen(u, v), m) })
        }
        Doors => {
            let e = io(p);
            let gap = e * 0.52;
            let z = 0.86 + 0.14 * e;
            Box::new(move |u, v| {
                let d = (0.5 - gap - u).max(u - (0.5 + gap));
                if old {
                    let c = if u < 0.5 { g.at(u + gap, v) } else { g.at(u - gap, v) };
                    return mul(c, 1.0 - 0.25 * e * (-d.max(0.0) / 0.12).exp());
                }
                let c = mul(g.at(0.5 + (u - 0.5) / z, 0.5 + (v - 0.5) / z), 0.45 + 0.55 * e);
                part(mul(c, 1.0 - 0.55 * (-(-d).max(0.0) / 0.05).exp() * (1.0 - e)), (0.5 - d * g.w).clamp(0.0, 1.0))
            })
        }
        Slices => {
            let n = 6.0;
            let (z, dim) = (1.0 + 0.04 * io(p), 1.0 - 0.35 * soft(p));
            Box::new(move |u, v| {
                let i = (v * n).floor().clamp(0.0, n - 1.0);
                let e = out((p - 0.07 * i) / (1.0 - 0.07 * (n - 1.0)));
                let side = if i % 2.0 == 0.0 { 1.0 } else { -1.0 };
                let d = (1.0 - e) * 1.05;
                let x = u - d * side;
                let edge = if side > 0.0 { x } else { 1.0 - x };
                if old {
                    return mul(g.at(0.5 + (u - 0.5) / z, 0.5 + (v - 0.5) / z), dim * (1.0 - 0.4 * (-(-edge).max(0.0) / 0.05).exp() * (1.0 - e)));
                }
                let m = (edge * g.w + 0.5).clamp(0.0, 1.0);
                if m <= 0.0 { [0.0; 4] } else { part(slid(g, x, v, (1.0 - e).max(0.0).powf(1.2) * 0.16, false), m) }
            })
        }
        Cube => {
            let e = io(p);
            let far = 0.5 + 0.3 * (std::f32::consts::PI * e).sin();
            let (deep, turn) = (2.4, std::f32::consts::FRAC_PI_2 * if old { e } else { e - 1.0 });
            let (sn, cs) = turn.sin_cos();
            let (nx, nz, tx, tz) = (-sn, -cs, cs, -sn);
            let (ax, az) = (nx * 0.5, far + nz * 0.5);
            let mut dark = [0.0f32; 3];
            if old {
                for i in 0..64 {
                    let c = g.at(((i % 8) as f32 + 0.5) / 8.0, ((i / 8) as f32 + 0.5) / 8.0);
                    (0..3).for_each(|k| dark[k] += c[k] / 64.0 * 0.22);
                }
            }
            Box::new(move |u, v| {
                let (x, y) = (u - 0.5, v - 0.5);
                let back = if old { let k = 1.25 - v; [dark[0] * k, dark[1] * k, dark[2] * k, 1.0] } else { [0.0; 4] };
                let det = tx * deep - x * tz;
                if det.abs() < 1e-5 {
                    return back;
                }
                let k = (tx * (az + deep) - ax * tz) / det;
                let a = (x * (az + deep) - deep * ax) / det;
                if k <= 0.0 || nx * x + nz * deep >= 0.0 {
                    return back;
                }
                let b = y * k;
                let m = g.inside(a + 0.5, b + 0.5);
                if m <= 0.0 { back } else { over(part(mul(g.at(a + 0.5, b + 0.5), 0.35 + 0.65 * (-nz).max(0.0)), m), back) }
            })
        }
        Bend => {
            let (e, sp) = (io(p), speed(p));
            Box::new(move |u, v| {
                let y = v + e - 0.16 * sp * (std::f32::consts::PI * u).sin();
                let m = ((y - 1.0) * g.h + 0.5).clamp(0.0, 1.0);
                if !old && m <= 0.0 {
                    return [0.0; 4];
                }
                let c = g.at(u, if old { y } else { y - 1.0 });
                let c = white(mul(c, 1.0 - 0.38 * sp * (std::f32::consts::PI * u).cos().powi(2)), 0.06 * sp * bell((u - 0.42) / 0.12));
                if old { c } else { part(c, m) }
            })
        }
        Ink => {
            if old {
                return Box::new(move |u, v| g.at(u, v));
            }
            let spots = [(s.spot.0 - 0.18, s.spot.1 - 0.12), (s.spot.0 + 0.24, s.spot.1 + 0.2), (s.spot.0 + 0.3, s.spot.1 - 0.38)];
            let calm = (3.0 * (1.0 - p)).min(1.0);
            let far = move |u: f32, v: f32| {
                let near = spots.iter().map(|q| ((u - q.0) * r).hypot(v - q.1)).fold(f32::MAX, f32::min);
                let (x, y) = (u * r, v);
                let bend = 0.5 * clouds(x * 7.0, y * 7.0, seed + 3, 3);
                near + 0.42 * clouds(x * 4.0 + bend, y * 4.0 + bend, seed, 5)
            };
            let all = Field::new(48, 64, far);
            let (lo, hi) = all.v.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
            let line = lo - 0.05 + (hi - lo + 0.14) * curve(0.35, 0.0, 0.6, 1.0, p);
            Box::new(move |u, v| {
                let f = far(u, v);
                let m = ss(-0.012, 0.012, line - f);
                if m <= 0.0 { [0.0; 4] } else { part(mul(g.at(u, v), 1.0 - 0.62 * bell((line - f).max(0.0) / 0.05) * calm), m) }
            })
        }
        Liquid => {
            let q = arch * arch;
            let small = 96;
            let tall = ((small as f32 / r) as usize).clamp(12, 400);
            let hill = |u: f32, v: f32| clouds(u * 2.1 + 1.3, v * 2.1 / r - p * 0.9, seed, 2) - 0.5 + 0.35 * (clouds(u * 4.3, v * 4.3 / r + p * 1.4, seed + 5, 2) - 0.5);
            let top = Field::new(small, tall, hill).eased(5);
            let (du, dv) = (1.0 / small as f32, 1.0 / tall as f32);
            let gx = Field::new(small, tall, |u, v| (top.at(u + du, v) - top.at(u - du, v)) / (2.0 * du)).eased(3);
            let gy = Field::new(small, tall, |u, v| (top.at(u, v + dv) - top.at(u, v - dv)) / (2.0 * dv)).eased(3);
            let k = 0.035 * q * if old { 1.0 } else { -0.8 };
            let rise = 1.15 * soft(p) - 0.07;
            Box::new(move |u, v| {
                let (x, y) = (gx.at(u, v), gy.at(u, v));
                let d = (1.0 - v) + 0.55 * top.at(u, v) * arch - rise;
                let m = 1.0 - ss(-0.02, 0.02, d);
                if !old && m <= 0.0 {
                    return [0.0; 4];
                }
                let l = ((x * 0.5 + y * 0.8) * 0.55 - 0.42).clamp(0.0, 1.0).powf(1.5) * 0.4 + 0.38 * bell((d - 0.03) / 0.02);
                let c = white(g.mirror(u + k * x, v + k * y), l * q);
                if old { c } else { part(c, m) }
            })
        }
        Burn => {
            let line = -0.12 + 1.3 * p;
            let front = move |u: f32, v: f32| {
                let f = 0.86 * clouds(u * 2.6 * r, v * 2.6, seed, 4) + 0.14 * clouds(u * 20.0 * r, v * 20.0, seed + 9, 3);
                (f - 0.22) / 0.56 - 0.12 * (1.0 - ((u - 0.6) * r).hypot(v - 0.55)) - line
            };
            let on = (p * 8.0).min(1.0) * ((1.0 - p) * 8.0).min(1.0);
            Box::new(move |u, v| {
                let d = front(u, v);
                if !old {
                    return mul(g.at(u, v), 1.0 - 0.35 * (-(-d).max(0.0) / 0.03).exp() * on);
                }
                let m = (d * 250.0 + 0.5).clamp(0.0, 1.0);
                let ember = bell(d / 0.016) * (0.6 + 0.8 * clouds(u * 30.0, v * 30.0 + p * 9.0, seed + 4, 2)) * on;
                let core = bell(d / 0.006) * on;
                let burnt = 1.0 - ss(0.0, 0.14, d);
                let c = if m > 0.0 { g.at(u, v) } else { [0.0; 4] };
                let brown = burnt * (1.0 - burnt) * 1.5 * c[3];
                let c = mul(c, 1.0 - 0.93 * burnt);
                let c = part([c[0] + 0.18 * brown, c[1] + 0.07 * brown, c[2] + 0.01 * brown, c[3]], m);
                let l = |a: f32, b: f32| 1.0 - (1.0 - (ember * a).clamp(0.0, 1.0)) * (1.0 - (core * b).clamp(0.0, 1.0));
                over(glow([l(1.0, 1.0), l(0.36, 0.8), l(0.05, 0.35)]), c)
            })
        }
        Page => {
            let (e, h, roll) = (soft(p), 1.0 / r, 0.13);
            let lean = -0.42 * (1.0 - e);
            let (nx, ny) = (lean.cos(), lean.sin());
            let from = [(0.0, 0.0), (1.0, 0.0), (0.0, h), (1.0, h)].iter().map(|c| c.0 * nx + (c.1 - h / 2.0) * ny).fold(f32::MIN, f32::max) / nx + 0.02;
            let edge = from + (-roll * 3.4 - from) * e;
            let on = (p * 12.0).min(1.0) * ((1.0 - p) * 12.0).min(1.0);
            Box::new(move |u, v| {
                let y = v * h;
                let d = (u - edge) * nx + (y - h / 2.0) * ny;
                if !old {
                    return mul(g.at(u, v), 1.0 - 0.5 * (-(d - roll * 0.4).max(0.0) / 0.09).exp() * (1.0 - 0.3 * e) * on);
                }
                if d > roll {
                    return [0.0; 4];
                }
                let spot = |s: f32| (u + (s - d) * nx, (y + (s - d) * ny) / h);
                let mut c = if d <= 0.0 {
                    g.at(u, v)
                } else {
                    let a = (d / roll).min(1.0).asin();
                    let q = spot(roll * a);
                    part(mul(g.at(q.0, q.1), 0.62 + 0.38 * a.cos()), g.inside(q.0, q.1))
                };
                let a = std::f32::consts::PI - if d > 0.0 { (d / roll).min(1.0).asin() } else { 0.0 };
                let q = spot(if d > 0.0 { roll * a } else { std::f32::consts::PI * roll - d });
                let m = g.inside(q.0, q.1);
                let away = (-q.0).max(q.0 - 1.0).max(0.0).hypot((-q.1).max(q.1 - 1.0).max(0.0) * h);
                c = over(shade(0.42 * (-away / 0.035).exp() * on * c[3]), c);
                if m > 0.0 {
                    let light = 0.8 + 0.2 * a.cos().abs() + if d > 0.0 { 0.14 * bell((std::f32::consts::PI - a - 0.75) / 0.4) } else { 0.0 };
                    let back = mul(mix(g.at(q.0, q.1), [0.97, 0.955, 0.925, 1.0], 0.86), light.min(1.0));
                    c = over(part(back, m), c);
                }
                c
            })
        }
        Tear => {
            if !old {
                let k = 0.62 + 0.38 * ss(0.0, 0.9, p);
                return Box::new(move |u, v| mul(g.at(u, v), k));
            }
            let q = ((p - 0.3) / 0.7).clamp(0.0, 1.0);
            let fall = inward(q) * 0.6 + 0.4 * q * q;
            let tip = ss(0.0, 0.34, p) * 1.25;
            let lean = ss(0.05, 0.34, p);
            let line = move |v: f32| 0.52 + 0.13 * (clouds(v * 3.3, 2.0, seed, 4) - 0.5) + 0.022 * (cloud(v * 70.0, 9.0, seed) - 0.5);
            Box::new(move |u, v| {
                let half = |k: f32, u: f32, v: f32| {
                    let (sn, cs) = (-k * (0.03 * lean + 0.42 * fall)).sin_cos();
                    let (cx, cy) = (0.5 + k * 0.38, 1.15);
                    let (dx, dy) = ((u - cx - k * (0.02 * lean + 0.25 * fall)) * r, v - cy - 1.15 * fall);
                    let (a, b) = ((dx * cs - dy * sn) / r + cx, dx * sn + dy * cs + cy);
                    let open = ss(0.0, 0.02, tip - b);
                    let e = if open > 0.0 { (a - line(b)) * k } else { (a - 0.5) * k };
                    (a, b, e, open)
                };
                let mut c = [0.0; 4];
                for k in [-1.0, 1.0] {
                    let (a, b, e, open) = half(k, u - 0.004, v - 0.012);
                    let far = e.min(a.min(1.0 - a)).min(b.min(1.0 - b) / r);
                    c = over(shade(0.42 * ss(-0.03, 0.02, far) * open.max(fall.min(1.0)) * lean), c);
                }
                for k in [-1.0, 1.0] {
                    let (a, b, e, open) = half(k, u, v);
                    let m = if open > 0.0 { (e * g.w + 0.5).clamp(0.0, 1.0) } else { (e >= 0.0) as u8 as f32 } * if lean > 0.0 || fall > 0.0 { g.inside(a, b) } else { 1.0 };
                    if m <= 0.0 {
                        continue;
                    }
                    let wide = if k > 0.0 { 0.016 } else { 0.006 } * (0.45 + cloud(a * 108.0, b * 178.0, seed + 2));
                    let bare = (1.0 - ss(wide * 0.8, wide, e)) * open;
                    let t = 0.9 + 0.1 * cloud(a * 200.0, b * 200.0, seed + 6);
                    c = over(part(mix(g.at(a, b), [0.98 * t, 0.97 * t, 0.95 * t, 1.0], bare), m), c);
                }
                c
            })
        }
        Shatter => {
            if !old {
                let z = 1.1 - 0.1 * out((p - CRACKED) / (1.0 - CRACKED));
                let k = 0.55 + 0.45 * ss(CRACKED, 0.8, p);
                return Box::new(move |u, v| mul(g.at(0.5 + (u - 0.5) / z, 0.5 + (v - 0.5) / z), k));
            }
            let sites = sites(s, r);
            let reach = p / CRACKED * 1.3 * r.max(1.0);
            Box::new(move |u, v| {
                let c = g.at(u, v);
                if ((u - s.spot.0) * r).hypot(v - s.spot.1) > reach {
                    return c;
                }
                let (mut a, mut b) = (f32::MAX, f32::MAX);
                for q in &sites {
                    let d = (u * r - q.0).hypot(v - q.1);
                    if d < a { (a, b) = (d, a) } else if d < b { b = d }
                }
                white(c, 0.75 * (1.0 - ss(0.0, 0.006, b - a)))
            })
        }
    }
}

const CRACKED: f32 = 0.13;

fn sites(s: &Step, r: f32) -> Vec<(f32, f32)> {
    let seed = s.seed as i32 * 101 + 7;
    let reach = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().map(|c: &(f32, f32)| ((c.0 - s.spot.0) * r).hypot(c.1 - s.spot.1)).fold(0.0, f32::max);
    (0..70)
        .map(|i| {
            let a = (i as f32 + grain(i, 1, seed)) * 2.399_963;
            let d = reach * ((i as f32 + 0.5) / 70.0).powf(0.8);
            (s.spot.0 * r + d * a.cos(), s.spot.1 + d * a.sin())
        })
        .collect()
}

fn cell(all: &[(f32, f32)], i: usize, r: f32) -> Vec<(f32, f32)> {
    let s = all[i];
    let mut shape = vec![(0.0, 0.0), (r, 0.0), (r, 1.0), (0.0, 1.0)];
    for (j, q) in all.iter().enumerate() {
        if j == i || shape.is_empty() {
            continue;
        }
        let (mx, my, nx, ny) = ((s.0 + q.0) / 2.0, (s.1 + q.1) / 2.0, q.0 - s.0, q.1 - s.1);
        let side = |p: (f32, f32)| (p.0 - mx) * nx + (p.1 - my) * ny;
        let mut kept = vec![];
        for k in 0..shape.len() {
            let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
            let (da, db) = (side(a), side(b));
            if da <= 0.0 {
                kept.push(a);
            }
            if (da < 0.0) != (db < 0.0) && da != db {
                let t = da / (da - db);
                kept.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        shape = kept;
    }
    shape
}

fn fly(g: &Page2, s: &Step, to: &mut [PremulRgba8]) {
    let r = g.w / g.h;
    let seed = s.seed as i32 * 101 + 7;
    let all = sites(s, r);
    let heart = (s.spot.0 * r, s.spot.1);
    let mut parts: Vec<(f32, usize, f32)> = (0..all.len())
        .map(|i| {
            let far = (all[i].0 - heart.0).hypot(all[i].1 - heart.1);
            let t = ((s.p - CRACKED - 0.12 * far.min(1.2)) / 0.62).clamp(0.0, 1.0);
            (1.0 + grain(i as i32, 11, seed) * 1.6 * t, i, t)
        })
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (w, h) = g.size;
    for (z, i, t) in parts {
        let shape = cell(&all, i, r);
        if shape.len() < 3 {
            continue;
        }
        let n = shape.len() as f32;
        let mid = shape.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 / n, a.1 + p.1 / n));
        let own = |k: i32| grain(i as i32, k, seed);
        let away = 2.1 * t * (0.7 + 0.6 * own(12));
        let pos = (mid.0 + (mid.0 - heart.0) * away, mid.1 + (mid.1 - heart.1) * away + 3.2 * t * t);
        let (sn, cs) = ((own(13) - 0.5) * 5.0 * t).sin_cos();
        let flat = ((own(14) - 0.5) * 7.0 * t).cos();
        let flat = flat.abs().max(0.08) * if flat < 0.0 { -1.0 } else { 1.0 };
        let glint = if flat.abs() > 0.93 && t > 0.02 && own(15) > 0.6 { 0.3 } else { 0.0 };
        let light = 0.82 + 0.18 * flat;
        let rim = (if own(16) > 0.3 { 0.5 } else { -0.2 }) * if t > 0.0 { 0.75 } else { 0.55 };
        let place = |p: (f32, f32)| {
            let (x, y) = ((p.0 - mid.0) * flat, p.1 - mid.1);
            (pos.0 + (x * cs - y * sn) * z, pos.1 + (x * sn + y * cs) * z)
        };
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &shape {
            let q = place(*p);
            (x0, y0, x1, y1) = (x0.min(q.0), y0.min(q.1), x1.max(q.0), y1.max(q.1));
        }
        let span = |a: f32, b: f32, k: f32, most: usize| ((a * k - 1.0).max(0.0) as usize, ((b * k + 2.0).max(0.0) as usize).min(most));
        let (cols, rows) = (span(x0 / r, x1 / r, w as f32, w), span(y0, y1, h as f32, h));
        let whole = shape.iter().enumerate().map(|(k, a)| { let b = shape[(k + 1) % shape.len()]; a.0 * b.1 - b.0 * a.1 }).sum::<f32>().signum();
        let sides: Vec<_> = (0..shape.len())
            .filter_map(|k| {
                let (a, b) = (shape[k], shape[(k + 1) % shape.len()]);
                let l = (b.0 - a.0).hypot(b.1 - a.1);
                (l > 1e-6).then(|| (a, (-(b.1 - a.1) / l * whole, (b.0 - a.0) / l * whole)))
            })
            .collect();
        for row in rows.0..rows.1 {
            for col in cols.0..cols.1 {
                let (x, y) = (((col as f32 + 0.5) / w as f32 * r - pos.0) / z, ((row as f32 + 0.5) / h as f32 - pos.1) / z);
                let q = ((x * cs + y * sn) / flat + mid.0, y * cs - x * sn + mid.1);
                let e = sides.iter().map(|(a, n)| (q.0 - a.0) * n.0 + (q.1 - a.1) * n.1).fold(f32::MAX, f32::min);
                let m = (e * h as f32 * z * if t > 0.0 { flat.abs() } else { 1.0 } + 0.5).clamp(0.0, 1.0);
                if m <= 0.0 {
                    continue;
                }
                let edge = (1.0 - ss(0.0, 0.0055, e)) * rim;
                let c = mul(g.at(q.0 / r, q.1), light + edge.min(0.0));
                let c = part(white(c, glint + edge.max(0.0)), m);
                let o = &mut to[row * w + col];
                let back = [o.r as f32 / 255.0, o.g as f32 / 255.0, o.b as f32 / 255.0, o.a as f32 / 255.0];
                *o = packed(over(c, back));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(w: u16, h: u16, f: impl Fn(usize, usize) -> [u8; 3]) -> Pixmap {
        let mut p = Pixmap::new(w, h);
        p.data_mut().iter_mut().enumerate().for_each(|(i, o)| {
            let c = f(i % w as usize, i / w as usize);
            *o = PremulRgba8 { r: c[0], g: c[1], b: c[2], a: 255 };
        });
        p
    }

    fn joined(a: &Pixmap, b: &Pixmap, turn: Turn, p: f32, way: (f32, f32)) -> Vec<[f32; 4]> {
        let step = |old| Step { turn, old, p, way, spot: (0.5, 0.5), seed: 3.0 };
        let (x, y) = (draw(a, &step(true)), draw(b, &step(false)));
        let c = |c: &PremulRgba8| [c.r, c.g, c.b, c.a].map(|v| v as f32 / 255.0);
        x.data().iter().zip(y.data()).map(|(x, y)| if turn.over() { over(c(x), c(y)) } else { over(c(y), c(x)) }).collect()
    }

    fn apart(a: &[[f32; 4]], b: &Pixmap) -> f32 {
        a.iter().zip(b.data()).map(|(x, y)| (x[0] - y.r as f32 / 255.0).abs() + (x[1] - y.g as f32 / 255.0).abs() + (x[2] - y.b as f32 / 255.0).abs()).sum::<f32>() / a.len() as f32
    }

    #[test]
    fn every_turn_begins_with_the_old_picture_ends_with_the_new_and_leaves_no_hole() {
        let (w, h) = (90u16, 160u16);
        let a = sheet(w, h, |x, y| if (x / 15 + y / 15) % 2 == 0 { [40, 90, 200] } else { [230, 220, 190] });
        let b = sheet(w, h, |x, y| if (x / 9 + y / 20) % 2 == 0 { [220, 70, 40] } else { [30, 40, 50] });
        for (name, turn, _) in ALL.iter().filter(|a| !matches!(a.1, Punch | Sheet | Through)) {
            let ways: Vec<(f32, f32)> = if turn.way().is_some() { vec![(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] } else { vec![(1.0, 0.0)] };
            for way in ways {
                let (first, last) = (apart(&joined(&a, &b, *turn, 0.0, way), &a), apart(&joined(&a, &b, *turn, 1.0, way), &b));
                assert!(first < 0.03, "{name} {way:?} begins {first} away from the old picture");
                assert!(last < 0.03, "{name} {way:?} ends {last} away from the new picture");
                for p in [0.1, 0.3, 0.5, 0.7, 0.9] {
                    let mid = joined(&a, &b, *turn, p, way);
                    let thin = mid.iter().map(|c| c[3]).fold(1.0, f32::min);
                    assert!(thin > 0.985, "{name} {way:?} at {p} lets the ground show through: {thin}");
                    assert!(mid.iter().flatten().all(|v| v.is_finite()), "{name} {way:?} at {p}");
                }
                let half = joined(&a, &b, *turn, 0.5, way);
                assert!(apart(&half, &a) > 0.05 && apart(&half, &b) > 0.05, "{name} {way:?} shows only one picture in the middle");
            }
        }
    }

    #[test]
    fn a_turn_goes_the_way_it_is_told() {
        let (w, h) = (120u16, 120u16);
        let (a, b) = (sheet(w, h, |_, _| [20, 20, 20]), sheet(w, h, |_, _| [240, 240, 240]));
        let bright = |way: (f32, f32), x: usize, y: usize| joined(&a, &b, Sweep, 0.5, way)[y * 120 + x][0];
        assert!(bright((1.0, 0.0), 5, 60) > 0.8 && bright((1.0, 0.0), 114, 60) < 0.2);
        assert!(bright((-1.0, 0.0), 5, 60) < 0.2 && bright((-1.0, 0.0), 114, 60) > 0.8);
        assert!(bright((0.0, 1.0), 60, 5) > 0.8 && bright((0.0, 1.0), 60, 114) < 0.2);
        assert!(bright((0.0, -1.0), 60, 5) < 0.2 && bright((0.0, -1.0), 60, 114) > 0.8);
    }

    #[test]
    fn a_clear_film_stays_clear_beside_a_turn() {
        let (a, b) = (Pixmap::new(60, 60), Pixmap::new(60, 60));
        for (name, turn, _) in ALL.iter().filter(|a| !matches!(a.1, Punch | Sheet | Through | Cube | Page | Tear | Burn | Melt)) {
            let most = joined(&a, &b, *turn, 0.5, turn.way().map_or((1.0, 0.0), |w| (w.0 as f32, w.1 as f32))).iter().map(|c| c[3].max(c[0])).fold(0.0, f32::max);
            assert!(most < 0.01, "{name} paints {most} where the film is clear");
        }
    }
}
