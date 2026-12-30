use crate::{
    alive,
    draw::{Op, Paint, Shape2, shot},
    film::{Film, Problem},
};
use rayon::prelude::*;
use vello_cpu::kurbo::{BezPath, Point, Shape};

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

fn guess(film: &Film, t: f64) -> Vec<f64> {
    let shot = shot(film, t);
    let spots: Vec<Point> = (0..CELLS * CELLS).map(|i| Point::new(((i % CELLS) as f64 + 0.5) * film.w as f64 / CELLS as f64, ((i / CELLS) as f64 + 0.5) * film.h as f64 / CELLS as f64)).collect();
    let mut out = vec![0.0; spots.len()];
    let mut open: Vec<(f64, Option<Vec<bool>>)> = vec![];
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
            Op::Layer(a) => open.push((*a as f64, None)),
            Op::Blend(_, a, p, at) => open.push((*a as f64, Some(holds(p, at)))),
            Op::Clip(p, at) => open.push((1.0, Some(holds(p, at)))),
            Op::Draw(shape, paint, at, a) => {
                let (Shape2::Path(p) | Shape2::Even(p) | Shape2::Image(_, _, p, _) | Shape2::Clip(_, _, _, p, _)) = shape else { continue };
                let (v, own) = match paint {
                    Paint::Solid(c) if matches!(shape, Shape2::Path(_) | Shape2::Even(_)) => (light([c.components[0], c.components[1], c.components[2]].map(f64::from)), c.components[3] as f64),
                    _ => (0.3, 1.0),
                };
                let k = open.iter().fold(own * *a as f64, |k, o| k * o.0);
                if k < 0.02 {
                    continue;
                }
                for (i, _) in holds(p, at).iter().enumerate().filter(|x| *x.1) {
                    if open.iter().all(|o| o.1.as_ref().is_none_or(|m| m[i])) {
                        out[i] += (v - out[i]) * k;
                    }
                }
            }
            Op::Frost(..) => {}
            _ => open.push((1.0, None)),
        }
    }
    out
}

pub fn seen(film: &Film) -> Vec<Problem> {
    let fps = film.fps as f64;
    let second = film.fps as usize;
    let times: Vec<f64> = (0..(film.end() * fps).round() as usize).map(|i| i as f64 / fps).collect();
    let all: Vec<Vec<f64>> = times.par_iter().map(|t| guess(film, *t)).collect();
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
