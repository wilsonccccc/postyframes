use crate::draw::{Op, Paint, Shape2};
use std::ops::Range;
use vello_cpu::{
    kurbo::{Affine, BezPath, PathEl, Rect, Shape},
    peniko::color::{AlphaColor, Srgb},
};

pub struct Flow {
    pub from: Vec<Range<usize>>,
    pub to: Range<usize>,
    pub at: f64,
    pub time: f64,
}

pub struct Caught {
    pub piece: usize,
    pub word: bool,
    pub ops: Vec<Op>,
}

const LAG: f64 = 0.16;
const REST: f64 = 1e-6;

impl Flow {
    pub fn on(&self, t: f64) -> bool {
        t > self.at + REST && t < self.at + self.time - REST
    }

    pub fn has(&self, i: usize) -> bool {
        self.to.contains(&i) || self.from.iter().any(|r| r.contains(&i))
    }

    pub fn hides(&self, i: usize, t: f64) -> bool {
        self.to.contains(&i) && t <= self.at + REST || t >= self.at + self.time - REST && self.from.iter().any(|r| r.contains(&i))
    }

    pub fn around(&self, d: &crate::vector::Drawing, g: usize) -> bool {
        let has = |i: usize| d.pieces.get(i).is_some_and(|p| p.groups.contains(&g));
        has(self.to.start) && self.from.iter().all(|r| has(r.start))
    }

    pub fn casts(&self, d: &crate::vector::Drawing, now: &crate::formula::Now, t: f64) -> [Option<crate::cast::Cast>; 2] {
        let of = |r: &Range<usize>| {
            let chain = &d.pieces.get(r.start)?.groups;
            let k = chain.iter().position(|g| d.groups[*g].cast.iter().any(Option::is_some) && !self.around(d, *g))?;
            let by = crate::cast::size(&chain[..=k].iter().fold(Affine::IDENTITY, |m, g| m * d.groups[*g].place));
            Some(d.groups[chain[k]].casts(now).map(|c| c.map(|c| crate::cast::Cast { off: c.off * by, soft: c.soft * by, ..c })))
        };
        let (from, to) = (self.from.iter().find_map(of).unwrap_or([None, None]), of(&self.to).unwrap_or([None, None]));
        let p = step((t - self.at) / self.time);
        [0, 1].map(|k| crate::cast::between(from[k], to[k], p))
    }

    pub fn end(&self) -> usize {
        self.from.iter().map(|r| r.end).chain([self.to.end]).max().unwrap_or(0)
    }

    pub fn mixed(&self, caught: Vec<Caught>, t: f64) -> Vec<Op> {
        let u = (t - self.at) / self.time;
        let side = |r: &Range<usize>| Side::of(caught.iter().filter(|c| r.contains(&c.piece)));
        let (from, to) = (self.from.iter().map(side).collect::<Vec<_>>(), side(&self.to));
        grown(from, &to, u)
    }
}

struct Item<'a> {
    path: BezPath,
    paint: &'a Paint,
    alpha: f32,
    line: Option<(f64, bool)>,
    even: bool,
    area: Rect,
    order: usize,
    lies: bool,
}

#[derive(Default)]
struct Side<'a> {
    items: Vec<Item<'a>>,
    loose: Vec<(&'a [Op], usize)>,
    back: Option<usize>,
    all: Rect,
}

impl<'a> Side<'a> {
    fn of(caught: impl Iterator<Item = &'a Caught>) -> Side<'a> {
        let mut out = Side::default();
        let mut order = 0;
        for c in caught {
            let plain = !c.word && c.ops.iter().all(|o| matches!(o, Op::Draw(Shape2::Path(_) | Shape2::Even(_) | Shape2::Line(..), _, _, _)));
            if !plain {
                order += 1;
                out.loose.push((&c.ops, order));
                continue;
            }
            for op in &c.ops {
                let Op::Draw(shape, paint, at, alpha) = op else { continue };
                let grow = at.determinant().abs().sqrt();
                let (path, line, even) = match shape {
                    Shape2::Path(p) => (p, None, false),
                    Shape2::Even(p) => (p, None, true),
                    Shape2::Line(p, w, round) => (p, Some((w * grow, *round)), false),
                    _ => continue,
                };
                let path = *at * path.clone();
                let area = path.bounding_box();
                if path.elements().len() < 2 || *alpha <= 0.002 {
                    continue;
                }
                order += 1;
                out.items.push(Item { path, paint, alpha: *alpha, line, even, area, order, lies: false });
            }
        }
        out.all = out.items.iter().map(|i| i.area).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO);
        let big = |i: &Item| i.line.is_none() && i.area.area() >= out.all.area() * 0.6;
        out.back = out.items.iter().position(big);
        for k in 1..out.items.len() {
            let r = out.items[k].area;
            let on = |j: usize| Some(j) != out.back && out.items[j].line.is_none() && { let q = out.items[j].area; q.area() > r.area() * 1.5 && q.inflate(1.0, 1.0).contains_rect(r) };
            out.items[k].lies = (0..k).any(on);
        }
        out
    }
}

fn color(p: &Paint) -> [f32; 4] {
    match p {
        Paint::Solid(c) => c.components,
        Paint::Shade(g, _) => {
            let n = g.stops.len().max(1) as f32;
            g.stops.iter().fold([0.0; 4], |s, c| {
                let c = c.color.to_alpha_color::<Srgb>().components;
                std::array::from_fn(|i| s[i] + c[i] / n)
            })
        }
        Paint::Tiles(_) => [0.5, 0.5, 0.5, 1.0],
    }
}

fn far(a: &Item, b: &Item, span: f64) -> f64 {
    let (x, y) = (color(a.paint), color(b.paint));
    let tint = (0..3).map(|i| (x[i] - y[i]).powi(2) as f64).sum::<f64>().sqrt();
    let big = |r: Rect| (r.width().max(1.0) * r.height().max(1.0)).ln();
    let kind = if a.line.is_some() == b.line.is_some() { 0.0 } else { 3.0 };
    let (c, r) = (a.area.center(), b.area);
    let near = (r.x0 - c.x).max(c.x - r.x1).max(0.0).hypot((r.y0 - c.y).max(c.y - r.y1).max(0.0));
    (c.distance(r.center()) * 0.3 + near) / span + (big(a.area) - big(b.area)).abs() * 0.12 + tint * 0.35 + kind + if a.lies == b.lies { 0.0 } else { 1.0 }
}

fn pairs(from: &[Side], to: &Side, ways: &[Option<Affine>]) -> Vec<(usize, usize, usize, bool)> {
    let mut out = vec![];
    let span = to.all.width().hypot(to.all.height()).max(1.0);
    let mut open: Vec<bool> = (0..to.items.len()).map(|k| Some(k) != to.back).collect();
    let mut left: Vec<(usize, usize)> = vec![];
    for (s, side) in from.iter().enumerate() {
        for k in 0..side.items.len() {
            match (side.back == Some(k), to.back) {
                (true, Some(b)) => out.push((s, k, b, s > 0)),
                _ => left.push((s, k)),
            }
        }
    }
    let mut all: Vec<(f64, usize, usize)> = vec![];
    for (n, (s, k)) in left.iter().enumerate() {
        let i = &from[*s].items[*k];
        let seen = Item { path: BezPath::new(), area: ways[*s].map_or(i.area, |w| w.transform_rect_bbox(i.area)), ..*i };
        all.extend((0..to.items.len()).filter(|t| open[*t]).map(|t| (far(&seen, &to.items[t], span), n, t)));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut free = vec![true; left.len()];
    for (_, n, t) in &all {
        if free[*n] && open[*t] {
            (free[*n], open[*t]) = (false, false);
            out.push((left[*n].0, left[*n].1, *t, false));
        }
    }
    let kin = |t: usize, line: bool| to.items[t].line.is_some() == line;
    for (_, n, t) in &all {
        if free[*n] && !from[left[*n].0].items[left[*n].1].lies && kin(*t, from[left[*n].0].items[left[*n].1].line.is_some()) {
            free[*n] = false;
            out.push((left[*n].0, left[*n].1, *t, true));
        }
    }
    let gone = (0..left.len()).filter(|n| free[*n] && from[left[*n].0].items[left[*n].1].lies);
    out.extend(gone.map(|n| (left[n].0, left[n].1, usize::MAX, true)));
    for t in (0..to.items.len()).filter(|t| open[*t]) {
        let best = all.iter().find(|a| a.2 == t && from[left[a.1].0].items[left[a.1].1].line.is_some() == to.items[t].line.is_some()).map(|a| left[a.1]);
        let back = || from.iter().enumerate().find_map(|(s, x)| x.back.or((!x.items.is_empty()).then_some(0)).map(|k| (s, k)));
        if let Some((s, k)) = best.or_else(back) {
            out.push((s, k, t, best.is_none()));
        }
    }
    out
}

fn carried(from: Rect, into: Rect) -> Affine {
    let k = |a: f64, b: f64| if a > 1e-6 { b / a } else { 1.0 };
    Affine::translate(into.center().to_vec2()) * Affine::scale_non_uniform(k(from.width(), into.width()), k(from.height(), into.height())) * Affine::translate(-from.center().to_vec2())
}

fn step(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if u < 0.5 { 4.0 * u.powi(3) } else { 1.0 - (2.0 - 2.0 * u).powi(3) / 2.0 }
}

fn tinted(a: &Paint, b: &Paint, p: f32) -> Paint {
    let (x, y) = (color(a), color(b));
    let light = |v: f32| v.max(0.0).powf(2.2);
    Paint::Solid(AlphaColor::new(std::array::from_fn(|i| if i == 3 { x[3] + (y[3] - x[3]) * p } else { (light(x[i]) + (light(y[i]) - light(x[i])) * p).powf(1.0 / 2.2) })))
}

fn between(a: Rect, b: Rect, p: f64) -> Rect {
    Rect::new(a.x0 + (b.x0 - a.x0) * p, a.y0 + (b.y0 - a.y0) * p, a.x1 + (b.x1 - a.x1) * p, a.y1 + (b.y1 - a.y1) * p)
}

fn alike(a: &BezPath, b: &BezPath) -> bool {
    a.elements().len() == b.elements().len() && a.elements().iter().zip(b.elements()).all(|(x, y)| std::mem::discriminant(x) == std::mem::discriminant(y))
}

fn outlines(p: &BezPath) -> usize {
    p.elements().iter().filter(|e| matches!(e, PathEl::MoveTo(_))).count()
}

fn faded(ops: &[Op], by: Affine, alpha: f32) -> Vec<Op> {
    if alpha <= 0.002 {
        return vec![];
    }
    let moved = ops.iter().map(|o| match o {
        Op::Draw(s, p, at, a) => Op::Draw(s.clone(), p.clone(), by * *at, *a),
        Op::Clip(p, at) => Op::Clip(p.clone(), by * *at),
        o => o.clone(),
    });
    [Op::Layer(alpha)].into_iter().chain(moved).chain([Op::Pop]).collect()
}

fn moved(a: &Side, b: &Side) -> Option<Affine> {
    let (x, y) = (&a.items[a.back?], &b.items[b.back?]);
    let dots = |p: &BezPath| p.elements().iter().filter_map(PathEl::end_point).collect::<Vec<_>>();
    let straight = carried(x.area, y.area);
    if !alike(&x.path, &y.path) {
        return Some(straight);
    }
    let (p, q) = (dots(&x.path), dots(&y.path));
    let (o, w) = (p[0], q[0]);
    let far = |v: &dyn Fn(usize) -> f64| (1..p.len()).max_by(|i, j| v(*i).total_cmp(&v(*j)));
    let Some(m) = far(&|i| (p[i] - o).hypot()) else { return Some(straight) };
    let Some(n) = far(&|i| (p[i] - o).cross(p[m] - o).abs()) else { return Some(straight) };
    let (e, f, g, h) = (p[m] - o, p[n] - o, q[m] - w, q[n] - w);
    let area = e.cross(f);
    if area.abs() < 1e-6 {
        return Some(straight);
    }
    let base = Affine::new([e.x, e.y, f.x, f.y, o.x, o.y]);
    Some(Affine::new([g.x, g.y, h.x, h.y, w.x, w.y]) * base.inverse()).filter(|m| m.determinant().abs() > 1e-6).or(Some(straight))
}

fn partly(m: Affine, p: f64) -> Affine {
    let (a, b) = (Affine::IDENTITY.as_coeffs(), m.as_coeffs());
    Affine::new(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * p))
}

fn ramp(u: f64, from: f64, to: f64) -> f64 {
    ((u - from) / (to - from)).clamp(0.0, 1.0)
}

fn drawn(a: &Item, by: Affine, alpha: f32) -> Vec<Op> {
    let path = by * a.path.clone();
    let shape = match a.line {
        Some((w, r)) => Shape2::Line(path, w * by.determinant().abs().sqrt(), r),
        None if a.even => Shape2::Even(path),
        None => Shape2::Path(path),
    };
    if alpha > 0.002 { vec![Op::Draw(shape, a.paint.clone(), Affine::IDENTITY, alpha)] } else { vec![] }
}

fn grown(from: Vec<Side>, to: &Side, u: f64) -> Vec<Op> {
    let holds = |a: &Side, b: &Side| a.all.area() > b.all.area() * 3.0 && a.all.inflate(1.0, 1.0).contains_rect(b.all);
    let under: Vec<bool> = from.iter().map(|a| from.iter().any(|b| !b.items.is_empty() && holds(a, b))).collect();
    let (low, high): (Vec<_>, Vec<_>) = from.into_iter().zip(under).partition(|x| x.1);
    let high: Vec<Side> = high.into_iter().map(|x| x.0).collect();
    let left = 1.0 - ramp(u, 0.38, 0.6);
    let mut out = vec![];
    for (s, _) in &low {
        let mut all: Vec<(usize, Vec<Op>)> = s.items.iter().map(|i| (i.order, drawn(i, Affine::IDENTITY, i.alpha))).chain(s.loose.iter().map(|(ops, k)| (*k, faded(ops, Affine::IDENTITY, 1.0)))).collect();
        all.sort_by_key(|x| x.0);
        out.push(Op::Layer(left as f32));
        out.extend(all.into_iter().flat_map(|x| x.1));
        out.push(Op::Pop);
    }
    out.extend(flown(&high, to, u));
    out
}

fn flown(from: &[Side], to: &Side, u: f64) -> Vec<Op> {
    let ways: Vec<Option<Affine>> = from.iter().map(|s| moved(s, to)).collect();
    let all = pairs(from, to, &ways);
    let ahead: Vec<usize> = from.iter().scan(0, |n, s| {
        let had = *n;
        *n += s.items.len() + s.loose.len() + 1;
        Some(had)
    }).collect();
    let slide = step(ramp(u, 0.0, 0.68));
    let slides: Vec<(Affine, Affine)> = ways.iter().map(|w| w.map_or((Affine::IDENTITY, Affine::IDENTITY), |w| {
        let m = partly(w, slide);
        (m, m * w.inverse())
    })).collect();
    let span = (to.all.width() + to.all.height()).max(1.0);
    let when = |s: usize, t: usize| -> f64 {
        let c = to.items[t].area.center() - to.all.origin();
        let lag = LAG * ((c.x + c.y) / span).clamp(0.0, 1.0);
        let first = if ways[s].is_some() { 0.36 } else { 0.0 };
        step(ramp(u, first + lag, 1.0 - LAG + lag))
    };
    let early = if ways.iter().any(Option::is_some) { slide < 0.96 } else { u < 0.5 };
    let mut out: Vec<((usize, usize), Vec<Op>)> = vec![];
    for (s, k, t, spare) in all {
        if t == usize::MAX {
            let a = &from[s].items[k];
            let alpha = a.alpha * (1.0 - ramp(u, 0.2, 0.42)) as f32;
            out.push(((ahead[s] + a.order, 0), drawn(a, slides[s].0, alpha)));
            continue;
        }
        let (a, b) = (&from[s].items[k], &to.items[t]);
        let back = to.back == Some(t) && from[s].back == Some(k);
        let p = if back { slide } else { when(s, t) };
        let key = match (back, early) {
            (true, false) => (0, 0),
            (_, true) => (ahead[s] + a.order, t),
            _ => (b.order, ahead[s] + a.order),
        };
        if spare && !back && from[s].back == Some(k) {
            let area = slides[s].1.transform_rect_bbox(b.area);
            let into = between(Rect::from_center_size(area.center(), area.size() * 0.55), area, step(ramp(u, 0.45, 0.9)));
            let by = carried(area, into) * slides[s].1;
            out.push(((if early { usize::MAX - 1 } else { b.order }, b.order), drawn(b, by, b.alpha * ramp(u, 0.45, 0.75) as f32)));
            continue;
        }
        let gone = match (spare, back) {
            (true, true) => 1.0 - ramp(slide, 0.6, 0.95),
            (true, false) if !alike(&a.path, &b.path) => 1.0 - ramp(p, 0.1, 0.5),
            _ => 1.0,
        };
        let alpha = (a.alpha + (b.alpha - a.alpha) * p as f32) * gone as f32;
        if alpha <= 0.002 {
            continue;
        }
        let (old, new) = if back { (a.path.clone(), b.path.clone()) } else { (slides[s].0 * a.path.clone(), slides[s].1 * b.path.clone()) };
        let mut ops = vec![];
        if outlines(&old) == outlines(&new) {
            let path = if alike(&old, &new) {
                crate::vector::blend(&old, &new, p)
            } else {
                let (x, y) = (old.bounding_box(), new.bounding_box());
                let now = between(x, y, p);
                crate::vector::blend(&(carried(x, now) * old), &(carried(y, now) * new), step(ramp(p, 0.25, 0.75)))
            };
            let shape = match (a.line, b.line) {
                (Some((v, r)), Some((w, q))) => Shape2::Line(path, v + (w - v) * p, if p < 0.5 { r } else { q }),
                (None, None) if a.even || b.even => Shape2::Even(path),
                (None, None) => Shape2::Path(path),
                (Some((v, r)), None) => if p < 0.5 { Shape2::Line(path, v, r) } else { Shape2::Path(path) },
                (None, Some((w, r))) => if p < 0.5 { Shape2::Path(path) } else { Shape2::Line(path, w, r) },
            };
            match (a.paint, b.paint) {
                (Paint::Solid(_), Paint::Solid(_)) => ops.push(Op::Draw(shape, tinted(a.paint, b.paint, p as f32), Affine::IDENTITY, alpha)),
                _ => {
                    ops.push(Op::Draw(shape.clone(), a.paint.clone(), Affine::IDENTITY, alpha));
                    ops.push(Op::Draw(shape, b.paint.clone(), Affine::IDENTITY, alpha * p as f32));
                }
            }
        } else {
            let (x, y) = (old.bounding_box(), new.bounding_box());
            let now = between(x, y, p);
            let shape = |i: &Item, path: BezPath| match i.line {
                Some((w, r)) => Shape2::Line(path, w, r),
                None if i.even => Shape2::Even(path),
                None => Shape2::Path(path),
            };
            ops.push(Op::Draw(shape(a, old), a.paint.clone(), carried(x, now), alpha * (2.0 - 2.0 * p).clamp(0.0, 1.0) as f32));
            ops.push(Op::Draw(shape(b, new), b.paint.clone(), carried(y, now), alpha * (2.0 * p).clamp(0.0, 1.0) as f32));
        }
        out.push((key, ops));
    }
    let last = usize::MAX;
    for (s, side) in from.iter().enumerate() {
        for (ops, order) in &side.loose {
            out.push(((if early { ahead[s] + order } else { last }, 0), faded(ops, slides[s].0, (1.0 - ramp(u, 0.15, 0.45)) as f32)));
        }
    }
    for (ops, order) in &to.loose {
        out.push(((last, *order), faded(ops, slides.first().map_or(Affine::IDENTITY, |s| s.1), ramp(u, 0.62, 0.95) as f32)));
    }
    out.sort_by_key(|o| o.0);
    out.into_iter().flat_map(|o| o.1).collect()
}

pub fn melted(film: &crate::film::Film) -> Vec<crate::film::Problem> {
    let mut out = vec![];
    for s in &film.scenes {
        for n in &s.nodes {
            let crate::film::Kind::Drawing(d) = &n.kind else { continue };
            let mut shaped: Vec<Option<&[usize]>> = vec![None; d.groups.len()];
            for p in d.pieces.iter().filter(|p| p.word.is_none()) {
                p.groups.iter().enumerate().for_each(|(k, g)| shaped[*g] = Some(&p.groups[..k]));
            }
            let fades = |g: &crate::vector::Group| g.live.as_ref().is_some_and(|l| l.has("opacity")) || g.moves.iter().any(|m| m.frames.0.iter().any(|f| f.opacity.is_some()));
            let fades: Vec<usize> = (0..d.groups.len()).filter(|g| shaped[*g].is_some() && fades(&d.groups[*g])).collect();
            let outline = |g: usize| d.pieces.iter().filter(move |p| p.groups.contains(&g)).map(|p| p.path.elements());
            if fades.len() < 2 {
                continue;
            }
            let seen = |g: usize, t: f64| {
                let g = &d.groups[g];
                let pose = crate::draw::pose(g.look(t), &g.moves, t, g.area);
                let live = g.live.as_ref().map(|l| l.at(&crate::formula::Now { t, u: 0.0, slots: &d.slots(t - n.since) }));
                let own = live.as_ref().and_then(|a| a.get("opacity")).and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
                let place = live.as_ref().and_then(|a| a.get("transform")).and_then(|v| crate::vector::transform(v).ok()).unwrap_or(g.place);
                (if g.here(t) { pose.opacity * own } else { 0.0 }, (place * pose.at).transform_rect_bbox(g.area))
            };
            let mut told: Vec<usize> = vec![];
            let steps = (film.reads(s) / 0.05) as usize;
            let mut was: Vec<(f64, Rect)> = fades.iter().map(|g| seen(*g, 0.0)).collect();
            for k in 1..=steps {
                let t = k as f64 * 0.05;
                let now: Vec<(f64, Rect)> = fades.iter().map(|g| seen(*g, t)).collect();
                let half = |i: usize| (0.15..0.85).contains(&now[i].0);
                for i in (0..fades.len()).filter(|i| half(*i) && now[*i].0 < was[*i].0 - 0.01) {
                    for j in (0..fades.len()).filter(|j| half(*j) && now[*j].0 > was[*j].0 + 0.01) {
                        let (a, b) = (now[i].1, now[j].1);
                        let big = a.area().max(b.area());
                        if told.contains(&fades[j]) || shaped[fades[i]] != shaped[fades[j]] || outline(fades[i]).eq(outline(fades[j])) || big < d.view.area() * 0.03 || a.intersect(b).area() < big * 0.5 {
                            continue;
                        }
                        told.push(fades[j]);
                        let called = |g: usize, r: Rect| match d.groups[g].name.as_str() {
                            n if n.contains('#') => n.to_string(),
                            n => format!("the <{n}> at {:.0},{:.0} ({:.0}×{:.0})", r.x0, r.y0, r.width(), r.height()),
                        };
                        let (old, new) = (called(fades[i], a), called(fades[j], b));
                        let from = (0..k).rev().map(|k| k as f64 * 0.05).find(|t| seen(fades[j], *t).0 < 0.01).unwrap_or(0.0);
                        out.push(crate::film::Problem { error: false, code: "cross-fade", text: format!("{old} and {new} only fade into each other: two half clear drawings over each other look like mud. Let the old one turn into the new: give both an id, write becomes=\"#old\" at=\"{:.1}s\" time=\"1s\" on the new one, and take both opacity changes away. For a page or a flap that turns over use fold=\"left\"", from), place: format!("{} {}", s.id, n.label), time: Some((s.start + t, s.start + t)) });
                    }
                }
                was = now;
            }
        }
    }
    out
}
