use crate::{
    alive,
    draw::{Op, Paint, Shape2, shot},
    film::{Film, Problem},
};
use rayon::prelude::*;
use std::{collections::HashMap, sync::Mutex};
use vello_cpu::{color::{AlphaColor, Srgb}, kurbo::{BezPath, Point, Shape}};

const CELLS: usize = 10;
const JUMP: f64 = 0.1;
const BRIGHT: f64 = 0.8;
const TURNS: usize = 7;
const LARGE: f64 = 0.1;
const LONGEST: f64 = 3.0;

fn line(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn light(c: [f64; 3]) -> f64 {
    0.2126 * line(c[0]) + 0.7152 * line(c[1]) + 0.0722 * line(c[2])
}

fn turns(all: &[Vec<f64>], large: f64) -> Vec<(usize, f64)> {
    let Some(first) = all.first() else { return vec![] };
    let mut state: Vec<(f64, f64, i8)> = first.iter().map(|v| (*v, *v, 0)).collect();
    let mut net = vec![0.0; all.len()];
    for (i, f) in all.iter().enumerate().skip(1) {
        for (s, v) in state.iter_mut().zip(f) {
            if v - s.0 >= JUMP && s.0 < BRIGHT && s.2 != 1 {
                *s = (*v, *v, 1);
                net[i] += 1.0;
            } else if s.1 - v >= JUMP && *v < BRIGHT && s.2 != -1 {
                *s = (*v, *v, -1);
                net[i] -= 1.0;
            } else {
                (s.0, s.1) = (s.0.min(*v), s.1.max(*v));
            }
        }
    }
    let n = first.len().max(1) as f64;
    let mut out: Vec<(usize, f64)> = vec![];
    for i in 0..net.len() {
        let near: f64 = net[i.saturating_sub(1)..(i + 2).min(net.len())].iter().sum::<f64>() / n;
        if near.abs() < large {
            continue;
        }
        match out.last_mut() {
            Some(l) if l.1.signum() == near.signum() => l.1 = if near.abs() > l.1.abs() { near } else { l.1 },
            _ => out.push((i, near)),
        }
    }
    out
}

fn quick(turns: &[(usize, f64)], second: usize) -> Vec<&[(usize, f64)]> {
    turns.windows(TURNS).filter(|w| w[TURNS - 1].0 - w[0].0 < second).collect()
}

type Ink = [f64; 3];
type Known = Mutex<HashMap<u64, (Ink, f64)>>;

const FOOTAGE: Ink = [0.584; 3];

fn unline(v: f64) -> f64 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn colour(c: &AlphaColor<Srgb>) -> (Ink, f64) {
    let [r, g, b, a] = c.components.map(f64::from);
    ([r, g, b], a)
}

fn blend(all: impl Iterator<Item = (Ink, f64)>) -> (Ink, f64) {
    let (sum, solid, n) = all.fold(([0.0; 3], 0.0, 0.0), |s, (c, a)| (std::array::from_fn(|i| s.0[i] + line(c[i]) * a), s.1 + a, s.2 + 1.0));
    (sum.map(|v| unline(v / f64::max(solid, 1e-6))), solid / f64::max(n, 1.0))
}

fn photo(pic: &crate::clip::Pic) -> (Ink, f64) {
    let map = pic.get();
    let px = map.data_as_u8_slice().as_chunks::<4>().0;
    blend(px.iter().step_by((px.len() / 4096).max(1) | 1).map(|p| {
        let a = p[3] as f64;
        if a < 1.0 { ([0.0; 3], 0.0) } else { ([p[0], p[1], p[2]].map(|v| v as f64 / a), a / 255.0) }
    }))
}

fn guess(film: &Film, t: f64, known: &Known) -> Vec<f64> {
    let shot = shot(film, t);
    let spots: Vec<Point> = (0..CELLS * CELLS).map(|i| Point::new(((i % CELLS) as f64 + 0.5) * film.w as f64 / CELLS as f64, ((i / CELLS) as f64 + 0.5) * film.h as f64 / CELLS as f64)).collect();
    let mut out = vec![0.0; spots.len()];
    let mut open: Vec<(f64, Option<Vec<bool>>, Option<&[crate::effects::Effect]>)> = vec![];
    let holds = |p: &BezPath, at: &vello_cpu::kurbo::Affine| -> Vec<bool> {
        let around = p.bounding_box();
        let back = at.inverse();
        spots.iter().map(|s| back * *s).map(|s| around.contains(s) && p.contains(s)).collect()
    };
    for op in shot.ops.iter() {
        match op {
            Op::Pop => {
                open.pop();
            }
            Op::Layer(a) => open.push((*a as f64, None, None)),
            Op::Look(list, ..) => open.push((1.0, None, Some(list.as_slice()))),
            Op::Blend(_, a, p, at) => open.push((*a as f64, Some(holds(p, at)), None)),
            Op::Clip(p, at) => open.push((1.0, Some(holds(p, at)), None)),
            Op::Draw(shape, paint, at, a) => {
                let (Shape2::Path(p) | Shape2::Even(p) | Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _)) = shape else { continue };
                let (ink, own) = match (shape, paint) {
                    (Shape2::Image(pic, tag, ..), _) => {
                        let had = known.lock().ok().and_then(|k| k.get(tag).copied());
                        had.unwrap_or_else(|| {
                            let v = photo(pic);
                            if let Ok(mut k) = known.lock() {
                                k.insert(*tag, v);
                            }
                            v
                        })
                    }
                    (Shape2::Clip(..), _) | (_, Paint::Tiles(_)) => (FOOTAGE, 1.0),
                    (_, Paint::Solid(c)) => colour(c),
                    (_, Paint::Shade(g, _)) => blend(g.stops.iter().map(|s| colour(&s.color.to_alpha_color::<Srgb>()))),
                };
                let k = open.iter().fold(own * *a as f64, |k, o| k * o.0);
                if k < 0.02 {
                    continue;
                }
                let v = light(open.iter().rev().filter_map(|o| o.2).fold(ink, |c, list| crate::effects::roughly(c, list)));
                for (i, _) in holds(p, at).iter().enumerate().filter(|x| *x.1) {
                    if open.iter().all(|o| o.1.as_ref().is_none_or(|m| m[i])) {
                        out[i] += (v - out[i]) * k;
                    }
                }
            }
            Op::Frost(..) => {}
            _ => open.push((1.0, None, None)),
        }
    }
    out
}

pub fn seen(film: &Film) -> Vec<Problem> {
    let fps = film.fps as f64;
    let second = film.fps as usize;
    let times: Vec<f64> = (0..(film.end() * fps).round() as usize).map(|i| i as f64 / fps).collect();
    let known = Known::default();
    let all: Vec<Vec<f64>> = times.par_iter().map(|t| guess(film, *t, &known)).collect();
    let found = turns(&all, LARGE * 0.6);
    let spans = quick(&found, second).into_iter().map(|w| (w[0].0, w[TURNS - 1].0));
    let mut near: Vec<(usize, usize)> = vec![];
    for s in spans {
        match near.last_mut() {
            Some(n) if s.0 <= n.1 + second / 2 => n.1 = n.1.max(s.1),
            _ => near.push(s),
        }
    }
    near.iter().filter_map(|(a, b)| {
        let from = a.saturating_sub(1);
        let to = (*b + 1).min(times.len() - 1).min(from + (LONGEST * fps) as usize);
        let real: Vec<Vec<f64>> = alive::drawn(film, &times[from..=to]).iter().map(|p| p.iter().map(|c| light(c.map(|v| v as f64 / 255.0))).collect()).collect();
        let real = turns(&real, LARGE);
        let quick = quick(&real, second);
        let share = quick.iter().flat_map(|w| w.iter()).map(|x| x.1.abs()).fold(0.0, f64::max);
        let speed = quick.iter().map(|w| (TURNS - 1) as f64 / 2.0 * fps / (w[TURNS - 1].0 - w[0].0).max(1) as f64).fold(0.0, f64::max);
        (!quick.is_empty()).then(|| {
            let (start, end) = (times[from], times[*b]);
            let scene = film.scenes.iter().rfind(|s| s.start <= start + 0.1);
            Problem {
                error: false,
                code: "flicker",
                text: format!("{:.0}% of the picture flashes between light and dark about {:.0} times a second. More than 3 flashes a second over a large area can cause seizures (WCAG 2.3.1), and many places refuse such a video. Let it change at most 3 times a second, or make the two tones closer", share * 100.0, speed.max(3.5).round()),
                place: scene.map_or(String::new(), |s| s.id.clone()),
                time: Some((start, end)),
            }
        })
    }).collect()
}
