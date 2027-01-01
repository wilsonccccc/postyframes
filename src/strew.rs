use crate::exact::sin_cos;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

pub const OWN: &str = "n as over apart clear sizes spin seed inside";
const MOST: usize = 500;
const TRIES: usize = 48;
const LIKE: &str = "over=\"floor 8 6\" (wide, deep), \"wall 6 9\" (wide, high), \"dome 10 8\" (radius, height), \"ball 2\" (radius), \"line 0 0 0, 4 0 2\" (points), all in a <world>, or \"area 0 0 1080 600\" (x, y, wide, high) in an <svg>";

type V = [f64; 3];

enum Over {
    Floor(f64, f64),
    Wall(f64, f64),
    Dome(f64, f64),
    Ball(f64),
    Line(Vec<V>),
    Area(f64, f64, f64, f64),
}

pub struct Copy {
    pub at: V,
    pub open: String,
    pub close: &'static str,
}

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn numbers(v: &str) -> Option<Vec<f64>> {
    v.split_whitespace().map(|x| x.parse::<f64>().ok().filter(|x| x.is_finite())).collect()
}

fn read(v: &str) -> Result<Over, String> {
    let bad = || format!("<repeat over=\"{v}\"> is not known. It is {LIKE}");
    let (name, rest) = v.trim().split_once(char::is_whitespace).ok_or_else(bad)?;
    if name == "line" {
        let points: Option<Vec<V>> = rest.split(',').map(|p| numbers(p).and_then(|p| <V>::try_from(p).ok())).collect();
        let points = points.filter(|p| p.len() > 1).ok_or_else(bad)?;
        if length(&points) < 1e-6 {
            return Err(format!("<repeat over=\"{v}\">: all points of the line are the same"));
        }
        return Ok(Over::Line(points));
    }
    let n = numbers(rest).ok_or_else(bad)?;
    let whole = |n: &[f64]| n.iter().all(|x| *x > 0.0);
    match (name, &n[..]) {
        ("floor", [a, b]) if whole(&n) => Ok(Over::Floor(*a, *b)),
        ("wall", [a, b]) if whole(&n) => Ok(Over::Wall(*a, *b)),
        ("dome", [a, b]) if whole(&n) => Ok(Over::Dome(*a, *b)),
        ("dome", [a]) if whole(&n) => Ok(Over::Dome(*a, *a)),
        ("ball", [a]) if whole(&n) => Ok(Over::Ball(*a)),
        ("area", [x, y, w, h]) if whole(&n[2..]) => Ok(Over::Area(*x, *y, *w, *h)),
        _ => Err(bad()),
    }
}

fn gap(a: V, b: V) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn closest(p: &[(V, V)]) -> f64 {
    (0..p.len()).flat_map(|i| (0..i).map(move |k| gap(p[i].0, p[k].0))).fold(f64::MAX, f64::min)
}

fn length(p: &[V]) -> f64 {
    p.windows(2).map(|w| gap(w[0], w[1])).sum()
}

fn unit(v: V) -> V {
    let k = gap(v, [0.0; 3]).max(1e-12);
    v.map(|x| x / k)
}

impl Over {
    fn place(&self, dice: &mut Dice) -> (V, V) {
        const UP: V = [0.0, 1.0, 0.0];
        let mut from = |size: f64| (dice.next() - 0.5) * size;
        match self {
            Over::Floor(w, d) => ([from(*w), 0.0, from(*d)], UP),
            Over::Wall(w, h) => ([from(*w), from(*h), 0.0], UP),
            Over::Area(x, y, w, h) => ([x + w / 2.0 + from(*w), y + h / 2.0 + from(*h), 0.0], UP),
            Over::Ball(r) => {
                let (up, (s, c)) = (from(2.0), sin_cos(from(1.0) * TAU));
                let wide = (1.0 - up * up).max(0.0).sqrt();
                let n = [wide * c, up, wide * s];
                (n.map(|v| v * r), n)
            }
            Over::Dome(r, h) => loop {
                let (up, (s, c), keep) = (from(1.0) + 0.5, sin_cos(from(1.0) * TAU), from(1.0) + 0.5);
                let wide = (1.0 - up * up).max(0.0).sqrt();
                let share = (wide * wide / (r * r) + up * up / (h * h)).sqrt() * r.min(*h);
                if keep <= share {
                    return ([wide * c * r, up * h, wide * s * r], unit([wide * c / r, up / h, wide * s / r]));
                }
            },
            Over::Line(_) => ([0.0; 3], UP),
        }
    }

    fn spread(&self, dice: &mut Dice, n: usize, apart: Option<f64>, clear: Option<f64>) -> Option<Vec<(V, V)>> {
        let middle = self.middle();
        let mut out: Vec<(V, V)> = vec![];
        while out.len() < n {
            let mut best: Option<((V, V), f64)> = None;
            for _ in 0..TRIES * if apart.is_some() { 8 } else { 1 } {
                let p = self.place(dice);
                if clear.is_some_and(|c| gap(p.0, middle) < c) {
                    continue;
                }
                let near = out.iter().map(|q| gap(p.0, q.0)).fold(f64::MAX, f64::min);
                if apart.is_some_and(|a| near >= a && near < a * 1.3) {
                    best = Some((p, near));
                    break;
                }
                if best.as_ref().is_none_or(|b| near > b.1) {
                    best = Some((p, near));
                }
            }
            let (p, near) = match best {
                Some(b) => b,
                None if out.is_empty() => return None,
                None => break,
            };
            if apart.is_some_and(|a| near < a) {
                break;
            }
            out.push(p);
        }
        Some(out)
    }

    fn middle(&self) -> V {
        match self {
            Over::Area(x, y, w, h) => [x + w / 2.0, y + h / 2.0, 0.0],
            _ => [0.0; 3],
        }
    }
}

fn along(p: &[V], n: usize) -> Vec<(V, V)> {
    let whole = length(p);
    (0..n).map(|k| {
        let mut rest = if n == 1 { whole / 2.0 } else { whole * k as f64 / (n - 1) as f64 };
        let mut it = p.windows(2).filter(|w| gap(w[0], w[1]) > 1e-9).peekable();
        while let Some(w) = it.next() {
            let long = gap(w[0], w[1]);
            if rest <= long + 1e-9 || it.peek().is_none() {
                let u = (rest / long).min(1.0);
                return ([0, 1, 2].map(|i| w[0][i] + (w[1][i] - w[0][i]) * u), [0, 1, 2].map(|i| (w[1][i] - w[0][i]) / long));
            }
            rest -= long;
        }
        (p[0], [1.0, 0.0, 0.0])
    }).collect()
}

fn short(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

pub fn copies(attrs: &HashMap<String, String>, n: Option<usize>) -> Result<Vec<Copy>, String> {
    let given = |k: &str| attrs.get(k).map(|v| v.trim());
    let said = given("over").unwrap_or("");
    let over = read(said)?;
    let one = |k: &str| given(k).map(|v| v.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).ok_or(format!("<repeat {k}=\"{v}\"> is one number"))).transpose();
    let apart = one("apart")?.filter(|v| *v > 0.0);
    let (clear, spin, seed) = (one("clear")?, one("spin")?, one("seed")?.unwrap_or(1.0));
    if clear.is_some() && !matches!(over, Over::Floor(..) | Over::Wall(..) | Over::Area(..)) {
        return Err("<repeat clear> keeps a circle in the middle free, on a floor, a wall or an area".into());
    }
    if given("inside").is_some() && !matches!(over, Over::Dome(..) | Over::Ball(..)) {
        return Err("<repeat inside> lets the copies of a dome or a ball point to the middle, and this is neither".into());
    }
    let sizes = given("sizes").map(|v| match numbers(v).as_deref() {
        Some([a, b]) if *a > 0.0 && b >= a => Ok((*a, *b)),
        _ => Err(format!("<repeat sizes=\"{v}\"> is the smallest and the largest copy, like sizes=\"0.6 1.3\"")),
    }).transpose()?.unwrap_or((1.0, 1.0));
    let fresh = || Dice((seed * 1000.0) as u64);
    let mut dice = fresh();
    let places: Vec<(V, V)> = if let Over::Line(p) = &over {
        let fit = apart.map(|a| (length(p) / a + 1e-6) as usize + 1);
        if n.is_none() && fit.is_some_and(|f| f > MOST) {
            return Err(many(apart));
        }
        let n = n.or(fit).ok_or("<repeat over> needs n=\"40\", how many, or apart=\"1\", how far from each other")?;
        if let Some(fit) = fit.filter(|f| *f < n) {
            return Err(crowded(n, fit, apart.unwrap_or(0.0), (length(p) / (n - 1) as f64 * 1000.0).floor() / 1000.0));
        }
        along(p, n)
    } else {
        if n.is_none() && apart.is_none() {
            return Err("<repeat over> needs n=\"40\", how many, or apart=\"1\", how far from each other".into());
        }
        let none = || format!("<repeat over=\"{said}\" clear=\"{}\"> leaves no place for anything", short(clear.unwrap_or(0.0)));
        let wanted = n.unwrap_or(MOST);
        let wide = n.map(|n| over.spread(&mut fresh(), n, None, clear).ok_or_else(none)).transpose()?;
        match (wide, apart) {
            (Some(wide), None) => wide,
            (Some(wide), Some(a)) if closest(&wide) >= a => wide,
            (_, apart) => {
                let out = over.spread(&mut fresh(), wanted, apart, clear).ok_or_else(none)?;
                if n.is_some() && out.len() < wanted {
                    let a = apart.unwrap_or(0.0);
                    let step = a / 1000.0;
                    let round = |v: f64| (v / step).floor() * step;
                    let mut nearer = round(a * (out.len() as f64 / wanted as f64).sqrt());
                    while over.spread(&mut fresh(), wanted, Some(nearer), clear).is_some_and(|o| o.len() < wanted) {
                        nearer = round(nearer * 0.92);
                    }
                    return Err(crowded(wanted, out.len(), a, nearer));
                }
                if n.is_none() && out.len() == MOST {
                    return Err(many(apart));
                }
                out
            }
        }
    };
    let flat = matches!(over, Over::Area(..));
    let free = matches!(over, Over::Floor(..) | Over::Dome(..) | Over::Ball(..));
    Ok(places.into_iter().map(|(at, n)| {
        let size = sizes.0 + (sizes.1 - sizes.0) * dice.next();
        let round = (dice.next() - 0.5) * 2.0 * spin.unwrap_or(if free { 180.0 } else { 0.0 });
        let [x, y, z] = at.map(short);
        if flat {
            return Copy { at, open: format!("<g transform=\"translate({x} {y}) rotate({}) scale({})\">", short(round), short(size)), close: "</g>" };
        }
        let n = if given("inside").is_some() { n.map(|v| -v) } else { n };
        let (lean, face, own) = match over {
            Over::Line(_) => (0.0, (-n[2]).atan2(n[0]) * 180.0 / PI, format!("0 {} 0", short(round))),
            Over::Wall(..) => (0.0, 0.0, format!("0 0 {}", short(round))),
            _ => (n[1].clamp(-1.0, 1.0).acos() * 180.0 / PI, if n[0].abs() + n[2].abs() < 1e-9 { 0.0 } else { n[0].atan2(n[2]) * 180.0 / PI }, format!("0 {} 0", short(round))),
        };
        Copy { at, open: format!("<group pos=\"{x} {y} {z}\" turn=\"{} {} 0\"><group turn=\"{own}\" scale=\"{}\">", short(lean), short(face), short(size)), close: "</group></group>" }
    }).collect())
}

fn many(apart: Option<f64>) -> String {
    format!("<repeat apart=\"{}\">: more than {MOST} fit there, and {MOST} is the most. Write n=\"{MOST}\" or fewer, which then stand farther from each other, or a larger apart=", short(apart.unwrap_or(0.0)))
}

fn crowded(wanted: usize, fit: usize, apart: f64, nearer: f64) -> String {
    format!("<repeat n=\"{wanted}\" apart=\"{}\">: only {fit} fit there that far from each other. Write n=\"{fit}\", or apart=\"{}\", or make the place larger", short(apart), short(nearer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(over: &str, n: Option<usize>, more: &[(&str, &str)]) -> Result<Vec<Copy>, String> {
        let mut a: HashMap<String, String> = more.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        a.insert("over".into(), over.into());
        copies(&a, n)
    }

    #[test]
    fn copies_keep_their_distance_lie_on_the_place_and_are_always_the_same() {
        for (over, on) in [
            ("floor 8 6", (|p: V| p[1] == 0.0 && p[0].abs() <= 4.0 && p[2].abs() <= 3.0) as fn(V) -> bool),
            ("wall 8 6", |p| p[2] == 0.0 && p[0].abs() <= 4.0 && p[1].abs() <= 3.0),
            ("dome 4 3", |p| p[1] >= 0.0 && ((p[0] / 4.0).powi(2) + (p[1] / 3.0).powi(2) + (p[2] / 4.0).powi(2) - 1.0).abs() < 1e-9),
            ("ball 2", |p| (gap(p, [0.0; 3]) - 2.0).abs() < 1e-9),
            ("area 10 20 8 6", |p| (10.0..=18.0).contains(&p[0]) && (20.0..=26.0).contains(&p[1])),
        ] {
            let a = made(over, Some(25), &[("apart", "0.8")]).unwrap();
            assert!(a.len() == 25 && a.iter().all(|c| on(c.at)), "{over}");
            for i in 0..25 {
                assert!((0..i).all(|k| gap(a[i].at, a[k].at) >= 0.8), "{over}");
            }
            let b = made(over, Some(25), &[("apart", "0.8")]).unwrap();
            assert!(a.iter().zip(&b).all(|(a, b)| a.open == b.open));
            assert!(made(over, Some(25), &[("apart", "0.8"), ("seed", "2")]).unwrap()[3].open != a[3].open);
            let full = made(over, None, &[("apart", "0.8")]).unwrap().len();
            assert!(full > 30, "{over} {full}");
            let m = made(over, Some(400), &[("apart", "0.8")]).err().unwrap();
            let fit: usize = m.split("Write n=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
            let near = m.split("or apart=\"").nth(1).unwrap().split('"').next().unwrap();
            assert!(made(over, Some(fit), &[("apart", "0.8")]).is_ok() && made(over, Some(400), &[("apart", near)]).is_ok(), "{over} {m}");
        }
        let few = made("floor 8 6", Some(12), &[("apart", "0.8")]).unwrap();
        assert!([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().all(|(x, z)| few.iter().filter(|c| c.at[0] * x > 0.0 && c.at[2] * z > 0.0).count() > 1), "few copies use the whole place");
        assert!(made("floor 8 6", Some(20), &[("clear", "2")]).unwrap().iter().all(|c| gap(c.at, [0.0; 3]) >= 2.0));
        let l = made("line 0 0 0, 4 0 0, 4 0 3", None, &[("apart", "1")]).unwrap();
        assert!(l.len() == 8 && l[7].at == [4.0, 0.0, 3.0] && l[0].at == [0.0; 3]);
        for over in ["line 0 0 0, 1000 0 0", "floor 90 90"] {
            assert!(made(over, None, &[("apart", "1")]).err().unwrap().contains("more than 500 fit"), "{over}");
        }
        for bad in ["floor", "floor 2", "roof 2 3", "ball -1", "line 0 0 0", "dome 0 0"] {
            assert!(made(bad, Some(3), &[]).err().unwrap().contains("floor 8 6"), "{bad}");
        }
    }
}
