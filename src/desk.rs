use crate::ear::Turn;
use std::collections::VecDeque;
use std::sync::Arc;

type Pair = [f32; 2];
type Pull<'a> = dyn FnMut() -> Vec<Pair> + 'a;

const RATE: f64 = 48000.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Band {
    Off { below: bool, hz: f64 },
    Shelf { below: bool, hz: f64, db: f64 },
    Peak { hz: f64, db: f64, q: f64 },
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Desk {
    pub eq: Vec<Band>,
    pub clean: f64,
    pub pitch: f64,
    pub room: Option<(usize, f64)>,
    pub echo: Option<(f64, f64)>,
    pub level: Vec<[f64; 2]>,
}

const PLACES: [(&str, &str); 7] = [("bass", "below 120"), ("mud", "300"), ("nose", "900"), ("mid", "1500"), ("presence", "3500"), ("hiss", "7000"), ("air", "above 10000")];
const LOOKS: [(&str, &str); 6] = [
    ("phone", "below 300 off, above 3400 off, 1800 +5"),
    ("radio", "below 150 off, above 6000 off, 2500 +4"),
    ("wall", "above 420 off, below 160 +3"),
    ("warm", "below 200 +3, above 7000 -3"),
    ("bright", "300 -2, above 6000 +4"),
    ("clear", "below 80 off, mud -3, presence +3, air +2"),
];

struct Kind {
    name: &'static str,
    rings: f64,
    size: f64,
    damp: f64,
    wait: f64,
}

const ROOMS: [Kind; 6] = [
    Kind { name: "small", rings: 0.35, size: 0.28, damp: 5200.0, wait: 0.002 },
    Kind { name: "room", rings: 0.6, size: 0.45, damp: 5000.0, wait: 0.006 },
    Kind { name: "bathroom", rings: 1.1, size: 0.3, damp: 9500.0, wait: 0.002 },
    Kind { name: "garage", rings: 1.6, size: 0.8, damp: 5600.0, wait: 0.012 },
    Kind { name: "hall", rings: 2.2, size: 1.2, damp: 7000.0, wait: 0.022 },
    Kind { name: "church", rings: 4.5, size: 1.8, damp: 6500.0, wait: 0.035 },
];

fn hertz(w: &str) -> Option<f64> {
    let w = w.to_lowercase();
    let w = w.strip_suffix("hz").unwrap_or(&w);
    let (w, by) = w.strip_suffix('k').map_or((w, 1.0), |v| (v, 1000.0));
    w.parse::<f64>().ok().map(|v| v * by).filter(|v| (20.0..=20000.0).contains(v))
}

fn decibel(w: &str) -> Option<f64> {
    let w = w.to_lowercase();
    w.strip_suffix("db").unwrap_or(&w).parse::<f64>().ok().filter(|v| v.abs() <= 24.0)
}

fn bands(v: &str) -> Result<Vec<Band>, String> {
    let bad = |why: String| format!("eq=\"{v}\": {why}. Write a name ({}), or places with dB, like eq=\"below 90Hz off, 300Hz -3, 3kHz +4, above 10kHz +2\". Places with a name: {}", LOOKS.map(|l| l.0).join(", "), PLACES.map(|p| p.0).join(", "));
    let mut out = vec![];
    for one in v.split(',') {
        let one = one.trim();
        if let Some(l) = LOOKS.iter().find(|l| l.0 == one) {
            out.extend(bands(l.1)?);
            continue;
        }
        let one = PLACES.iter().find_map(|p| one.strip_prefix(p.0).filter(|r| r.starts_with(' ')).map(|r| format!("{}{r}", p.1))).unwrap_or(one.to_string());
        let mut words: Vec<&str> = one.split_whitespace().filter(|w| !["hz", "db"].contains(&w.to_lowercase().as_str())).collect();
        let side = words.first().and_then(|w| match *w { "below" => Some(true), "above" => Some(false), _ => None });
        if side.is_some() {
            words.remove(0);
        }
        let [at, how] = words[..] else { return Err(bad(if one.is_empty() { "a part between the commas is empty".into() } else { format!("\"{one}\" is not understood") })) };
        let hz = hertz(at).ok_or_else(|| bad(format!("\"{at}\" is not a place from 20Hz to 20kHz")))?;
        out.push(match (side, how) {
            (Some(below), "off") => Band::Off { below, hz },
            (None, "off") => return Err(bad(format!("\"{one}\" needs a side: below {at} off, or above {at} off"))),
            (side, _) => {
                let db = decibel(how).ok_or_else(|| bad(format!("\"{how}\" is not a number of dB from -24 to +24")))?;
                side.map_or(Band::Peak { hz, db, q: 1.0 }, |below| Band::Shelf { below, hz, db })
            }
        });
    }
    Ok(out)
}

fn second(w: &str) -> Option<f64> {
    w.strip_suffix("ms").map(|n| (n, 0.001)).or(w.strip_suffix('s').map(|n| (n, 1.0))).unwrap_or((w, 1.0)).0.parse::<f64>().ok().map(|v| if w.ends_with("ms") { v * 0.001 } else { v }).filter(|v| *v >= 0.0)
}

pub fn volume(v: &str) -> Result<(f64, Vec<[f64; 2]>), String> {
    let like = "volume must be a number from 0 to 4, or change over time, like volume=\"0.4 0s, 0.1 2s, 0.1 5s, 0.4 6s\": how loud, then the second at which it is reached, counted from its start";
    let one = |w: &str| w.parse::<f64>().ok().filter(|n| (0.0..=4.0).contains(n));
    if let Some(n) = one(v.trim()) {
        return Ok((n, vec![]));
    }
    let mut out: Vec<[f64; 2]> = vec![];
    for (k, part) in v.split(',').enumerate() {
        let words: Vec<&str> = part.split_whitespace().collect();
        let point = match words[..] {
            [n] if k == 0 => one(n).map(|n| [0.0, n]),
            [n, t] => one(n).zip(second(t)).map(|(n, t)| [t, n]),
            _ => None,
        }.ok_or_else(|| format!("volume=\"{v}\": \"{}\" is not understood. {like}", part.trim()))?;
        if out.last().is_some_and(|l| l[0] > point[0]) {
            return Err(format!("volume=\"{v}\": the points go forward in time. {like}"));
        }
        out.push(point);
    }
    let most = out.iter().map(|p| p[1]).fold(0.0, f64::max);
    if out.len() < 2 || most == 0.0 {
        return Ok((most, vec![]));
    }
    out.iter_mut().for_each(|p| p[1] /= most);
    Ok((most, out))
}

pub fn scaled(old: &str, by: f64) -> Option<String> {
    let (most, level) = volume(old).ok().filter(|v| !v.1.is_empty())?;
    Some(level.iter().map(|p| format!("{} {}s", crate::film::tidy(p[1] * most * by), crate::film::tidy(p[0]))).collect::<Vec<_>>().join(", "))
}

impl Desk {
    pub fn read(get: &dyn Fn(&str) -> Option<String>) -> Result<Option<Box<Desk>>, String> {
        let mut d = Desk::default();
        let part = |k: &str, v: &str, most: f64| v.parse::<f64>().ok().filter(|n| (0.0..=most).contains(n)).ok_or(format!("{k}: \"{v}\" is a number from 0 to {most}"));
        if let Some(v) = get("eq") {
            d.eq = bands(v.trim())?;
        }
        if let Some(v) = get("clean") {
            d.clean = if v.trim().is_empty() { 0.6 } else { part("clean", v.trim(), 1.0).map_err(|m| format!("{m}: how much of the steady noise behind the voice goes, like clean=\"0.6\""))? };
        }
        if let Some(v) = get("pitch") {
            d.pitch = v.trim().parse::<f64>().ok().filter(|n| n.abs() <= 12.0).ok_or(format!("pitch=\"{v}\" is a number of semitones from -12 to 12, like pitch=\"-3\" for deeper. The length stays"))?;
        }
        if let Some(v) = get("room") {
            let mut words = v.split_whitespace();
            let name = words.next().unwrap_or("");
            let k = ROOMS.iter().position(|r| r.name == name).ok_or(format!("room=\"{v}\": use one of {}, and how much, like room=\"hall 0.3\"", ROOMS.each_ref().map(|r| r.name).join(", ")))?;
            let much = words.next().map_or(Ok(0.25), |w| part("room", w, 1.0))?;
            d.room = (much > 0.0).then_some((k, much));
        }
        if let Some(v) = get("echo") {
            let mut words = v.split_whitespace();
            let far = words.next().and_then(second).filter(|t| (0.02..=3.0).contains(t)).ok_or(format!("echo=\"{v}\": first when it comes back, from 20ms to 3s, then how loud from 0 to 0.9, like echo=\"0.3s 0.35\""))?;
            let much = words.next().map_or(Ok(0.35), |w| part("echo", w, 0.9))?;
            d.echo = (much > 0.0).then_some((far, much));
        }
        Ok((d != Desk::default()).then(|| Box::new(d)))
    }

    pub fn with(desk: Option<Box<Desk>>, level: Vec<[f64; 2]>) -> Option<Box<Desk>> {
        if level.is_empty() { desk } else { Some(Box::new(Desk { level, ..desk.map_or(Desk::default(), |d| *d) })) }
    }

    pub fn at(&self, t: f64) -> f64 {
        let k = self.level.partition_point(|p| p[0] <= t);
        match (k.checked_sub(1).map(|k| self.level[k]), self.level.get(k)) {
            (None, None) => 1.0,
            (Some(a), None) => a[1],
            (None, Some(b)) => b[1],
            (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]).max(1e-9),
        }
    }

    pub fn front(&self) -> bool {
        !self.eq.is_empty() || self.clean > 0.0 || self.pitch != 0.0
    }

    pub fn tail(&self) -> f64 {
        let ring = self.room.map_or(0.0, |(k, much)| ROOMS[k].wait + ROOMS[k].rings * (1.0 + much.log10() / 3.0).max(0.3));
        ring + self.echo.map_or(0.0, |(far, much)| far * (0.002f64.ln() / much.ln()).ceil().clamp(1.0, 60.0))
    }

    pub fn back(&self) -> Option<Back> {
        (self.room.is_some() || self.echo.is_some()).then(|| Back { room: self.room.map(|(k, much)| Hall::new(&ROOMS[k], much)), echo: self.echo.map(|(far, much)| Echo::new(far, much)) })
    }
}

#[derive(Clone)]
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 2],
}

impl Filter {
    fn run(&mut self, s: &mut Pair) {
        for (v, z) in s.iter_mut().zip(&mut self.z) {
            let x = *v as f64;
            let y = self.b[0] * x + z[0];
            z[0] = self.b[1] * x - self.a[0] * y + z[1];
            z[1] = self.b[2] * x - self.a[1] * y;
            *v = y as f32;
        }
    }

    fn of(b: [f64; 3], a: [f64; 3]) -> Filter {
        Filter { b: b.map(|v| v / a[0]), a: [a[1] / a[0], a[2] / a[0]], z: [[0.0; 2]; 2] }
    }

    fn all(band: &Band) -> Vec<Filter> {
        let turn = |hz: f64| (std::f64::consts::TAU * hz.min(RATE * 0.49) / RATE).sin_cos();
        match *band {
            Band::Off { below, hz } => [0.541_196_1, 1.306_563].map(|q| {
                let (s, c) = turn(hz);
                let k = s / (2.0 * q);
                let (edge, mid) = if below { ((1.0 + c) / 2.0, -1.0 - c) } else { ((1.0 - c) / 2.0, 1.0 - c) };
                Filter::of([edge, mid, edge], [1.0 + k, -2.0 * c, 1.0 - k])
            }).to_vec(),
            Band::Peak { hz, db, q } => {
                let ((s, c), g) = (turn(hz), 10f64.powf(db / 40.0));
                let k = s / (2.0 * q);
                vec![Filter::of([1.0 + k * g, -2.0 * c, 1.0 - k * g], [1.0 + k / g, -2.0 * c, 1.0 - k / g])]
            }
            Band::Shelf { below, hz, db } => {
                let ((s, c), g) = (turn(hz), 10f64.powf(db / 40.0));
                let (r, w) = (s * (2.0 * g).sqrt(), if below { 1.0 } else { -1.0 });
                let (p, m) = (g + 1.0, g - 1.0);
                vec![Filter::of([g * (p - w * m * c + r), 2.0 * g * w * (m - w * p * c), g * (p - w * m * c - r)], [p + w * m * c + r, -2.0 * w * (m + w * p * c), p + w * m * c - r])]
            }
        }
    }
}

const WIDE: usize = 2048;
const STEP: usize = WIDE / 4;
const HALF: usize = WIDE / 2 + 1;

fn window() -> Vec<f32> {
    (0..WIDE).map(|i| (std::f64::consts::PI * (i as f64 + 0.5) / WIDE as f64).sin() as f32).collect()
}

pub struct Print {
    turn: Turn,
    win: Vec<f32>,
    held: Vec<Pair>,
    soft: Vec<f32>,
    seen: Vec<[u32; 160]>,
    count: usize,
}

impl Print {
    pub fn new() -> Print {
        Print { turn: Turn::new(WIDE), win: window(), held: vec![], soft: vec![], seen: vec![[0; 160]; HALF], count: 0 }
    }

    pub fn feed(&mut self, data: &[Pair]) {
        self.held.extend(data);
        let mut at = 0;
        while at + WIDE <= self.held.len() {
            let part = &self.held[at..at + WIDE];
            at += STEP;
            if part.iter().flatten().map(|v| v * v).sum::<f32>() < 1e-9 * WIDE as f32 {
                self.soft.clear();
                continue;
            }
            let (mut re, mut im) = split(part, &self.win);
            self.turn.run(&mut re, &mut im);
            let p = powers(&re, &im);
            if self.soft.is_empty() {
                self.soft = p;
                self.count = 0;
                continue;
            }
            self.soft.iter_mut().zip(p).for_each(|(s, p)| *s += (p - *s) * 0.12);
            self.count += 1;
            if self.count > 6 {
                self.seen.iter_mut().zip(&self.soft).for_each(|(h, s)| h[((10.0 * s.max(1e-12).log10() + 120.0).clamp(0.0, 159.0)) as usize] += 1);
            }
        }
        self.held.drain(..at);
    }

    pub fn done(self) -> Arc<Vec<f32>> {
        Arc::new(self.seen.iter().map(|h| {
            let all: u32 = h.iter().sum();
            let mut sum = 0;
            let k = h.iter().position(|n| { sum += n; sum as f32 >= all as f32 * 0.1 && all > 0 });
            k.map_or(0.0, |k| 10f32.powf((k as f32 + 0.5 - 120.0) / 10.0) * 1.5)
        }).collect())
    }
}

fn split(part: &[Pair], win: &[f32]) -> (Vec<f32>, Vec<f32>) {
    part.iter().zip(win).map(|(s, w)| (s[0] * w, s[1] * w)).unzip()
}

fn powers(re: &[f32], im: &[f32]) -> Vec<f32> {
    (0..HALF).map(|k| { let j = (WIDE - k) % WIDE; (re[k] * re[k] + im[k] * im[k] + re[j] * re[j] + im[j] * im[j]) * 0.5 }).collect()
}

struct Clean {
    turn: Turn,
    win: Vec<f32>,
    held: Vec<Pair>,
    over: Vec<Pair>,
    noise: Arc<Vec<f32>>,
    was: Vec<f32>,
    floor: f32,
    drop: usize,
    left: usize,
}

impl Clean {
    fn new(much: f64, noise: Arc<Vec<f32>>) -> Clean {
        Clean { turn: Turn::new(WIDE), win: window(), held: vec![[0.0; 2]; WIDE - STEP], over: vec![[0.0; 2]; WIDE], noise, was: vec![0.0; HALF], floor: 10f64.powf(-(4.0 + 26.0 * much) / 20.0) as f32, drop: WIDE - STEP, left: 0 }
    }

    fn feed(&mut self, data: &[Pair]) -> Vec<Pair> {
        self.held.extend(data);
        self.left += data.len();
        self.run()
    }

    fn run(&mut self) -> Vec<Pair> {
        let (mut at, mut out) = (0, vec![]);
        while at + WIDE <= self.held.len() {
            let (mut re, mut im) = split(&self.held[at..at + WIDE], &self.win);
            at += STEP;
            self.turn.run(&mut re, &mut im);
            let raw: Vec<f32> = powers(&re, &im).iter().enumerate().map(|(k, p)| {
                let post = p / self.noise[k].max(1e-12);
                let prior = 0.92 * self.was[k] + 0.08 * (post - 1.0).max(0.0);
                let g = prior / (1.0 + prior);
                self.was[k] = g * g * post;
                g.max(self.floor)
            }).collect();
            for k in 0..HALF {
                let g = (raw[k.saturating_sub(1)] + 2.0 * raw[k] + raw[(k + 1).min(HALF - 1)]) * 0.25;
                let j = (WIDE - k) % WIDE;
                (re[k], im[k]) = (re[k] * g, im[k] * g);
                if j != k {
                    (re[j], im[j]) = (re[j] * g, im[j] * g);
                }
            }
            self.turn.run(&mut im, &mut re);
            let by = 0.5 / WIDE as f32;
            for (i, o) in self.over.iter_mut().enumerate() {
                *o = [o[0] + re[i] * self.win[i] * by, o[1] + im[i] * self.win[i] * by];
            }
            out.extend(self.over.drain(..STEP));
            self.over.resize(WIDE, [0.0; 2]);
        }
        self.held.drain(..at);
        let skip = self.drop.min(out.len());
        self.drop -= skip;
        out.drain(..skip);
        out.truncate(self.left);
        self.left -= out.len();
        out
    }

    fn done(&mut self) -> Vec<Pair> {
        self.held.extend(vec![[0.0; 2]; WIDE * 2]);
        self.run()
    }
}

const TAPS: usize = 16;
const PHASES: usize = 256;

struct Pitch {
    ratio: f64,
    run: crate::ramp::Paced,
    sinc: Vec<[f32; TAPS * 2]>,
    held: Vec<Pair>,
    from: usize,
    out: usize,
    queue: VecDeque<Pair>,
    got: usize,
    total: Option<usize>,
}

impl Pitch {
    fn new(half: f64) -> Pitch {
        let ratio = 2f64.powf(half / 12.0);
        let cut = (1.0 / ratio).min(1.0) * 0.95;
        let sinc = (0..PHASES).map(|p| std::array::from_fn(|i| {
            let x = i as f64 - (TAPS as f64 - 1.0) - p as f64 / PHASES as f64;
            let a = std::f64::consts::PI * x * cut;
            let s = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
            (s * cut * (0.5 + 0.5 * (std::f64::consts::PI * x / TAPS as f64).clamp(-std::f64::consts::PI, std::f64::consts::PI).cos())) as f32
        })).collect();
        Pitch { ratio, run: crate::ramp::Paced::new(&crate::ramp::Ramp::plain(1.0 / ratio), usize::MAX / 2), sinc, held: vec![[0.0; 2]; TAPS], from: 0, out: 0, queue: VecDeque::new(), got: 0, total: None }
    }

    fn next(&mut self, pull: &mut Pull) -> Vec<Pair> {
        let mut out = Vec::with_capacity(4800);
        while out.len() < 4800 {
            let x = self.out as f64 * self.ratio;
            let (k, f) = (x as usize, x.fract());
            let first = k + 1;
            while first + TAPS * 2 > self.from + self.held.len() {
                let (queue, got, total) = (&mut self.queue, &mut self.got, &mut self.total);
                let more = self.run.next(&mut |_| {
                    while queue.is_empty() && total.is_none() {
                        let new = pull();
                        *got += new.len();
                        if new.is_empty() {
                            *total = Some(*got);
                        }
                        queue.extend(new);
                    }
                    queue.pop_front().unwrap_or([0.0; 2])
                });
                self.held.extend(more);
            }
            if self.total.is_some_and(|t| self.out >= t) {
                break;
            }
            let row = &self.sinc[((f * PHASES as f64) as usize).min(PHASES - 1)];
            let part = &self.held[first - self.from..][..TAPS * 2];
            out.push(part.iter().zip(row).fold([0.0; 2], |o, (s, w)| [o[0] + s[0] * w, o[1] + s[1] * w]));
            self.out += 1;
        }
        let used = ((self.out as f64 * self.ratio) as usize).saturating_sub(self.from).min(self.held.len());
        self.held.drain(..used);
        self.from += used;
        out
    }
}

pub struct Front {
    eq: Vec<Filter>,
    clean: Option<Clean>,
    pitch: Option<Pitch>,
    done: bool,
}

impl Front {
    pub fn new(d: &Desk, noise: Option<Arc<Vec<f32>>>) -> Front {
        Front { eq: d.eq.iter().flat_map(Filter::all).collect(), clean: noise.filter(|_| d.clean > 0.0).map(|n| Clean::new(d.clean, n)), pitch: (d.pitch != 0.0).then(|| Pitch::new(d.pitch)), done: false }
    }

    pub fn next(&mut self, pull: &mut Pull) -> Vec<Pair> {
        let (clean, done) = (&mut self.clean, &mut self.done);
        let mut first = || {
            let Some(c) = clean else { return pull() };
            loop {
                if *done {
                    return vec![];
                }
                let got = pull();
                *done = got.is_empty();
                let out = if *done { c.done() } else { c.feed(&got) };
                if !out.is_empty() {
                    return out;
                }
            }
        };
        let mut out = match &mut self.pitch {
            Some(p) => p.next(&mut first),
            None => first(),
        };
        out.iter_mut().for_each(|s| self.eq.iter_mut().for_each(|f| f.run(s)));
        out
    }
}

pub fn run(d: &Desk, data: Vec<Pair>) -> Vec<Pair> {
    if !d.front() {
        return data;
    }
    let noise = (d.clean > 0.0).then(|| { let mut p = Print::new(); p.feed(&data); p.done() });
    let mut front = Front::new(d, noise);
    let (mut from, mut out) = (Some(data), vec![]);
    loop {
        let got = front.next(&mut || from.take().unwrap_or_default());
        if got.is_empty() {
            return out;
        }
        out.extend(got);
    }
}

struct Line {
    held: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(n: usize) -> Line {
        Line { held: vec![0.0; n.max(1)], at: 0 }
    }

    fn last(&self) -> f32 {
        self.held[self.at]
    }

    fn push(&mut self, v: f32) {
        self.held[self.at] = v;
        self.at = (self.at + 1) % self.held.len();
    }

    fn ago(&self, n: usize) -> f32 {
        self.held[(self.at + self.held.len() - n) % self.held.len()]
    }
}

struct Echo {
    line: [Line; 2],
    soft: Pair,
    much: f32,
}

impl Echo {
    fn new(far: f64, much: f64) -> Echo {
        let n = (far * RATE) as usize;
        Echo { line: [Line::new(n), Line::new(n)], soft: [0.0; 2], much: much as f32 }
    }

    fn run(&mut self, s: &mut Pair) {
        for c in 0..2 {
            self.soft[c] += (self.line[c].last() - self.soft[c]) * 0.55;
            let back = self.soft[c] * self.much;
            self.line[c].push(s[c] + back);
            s[c] += back;
        }
    }
}

const LINES: usize = 8;

struct Hall {
    wait: [Line; 2],
    early: [Vec<(usize, f32)>; 2],
    blur: [Vec<Line>; 2],
    lines: Vec<Line>,
    keep: [f32; LINES],
    soft: [f32; LINES],
    damp: f32,
    low: Pair,
    much: f32,
}

impl Hall {
    fn bare(r: &Kind) -> Hall {
        let n = |ms: f64| ((ms * 0.001 * RATE) as usize) | 1;
        let long = [29.7, 37.1, 41.1, 43.7, 53.3, 61.7, 71.9, 79.3].map(|ms| n(ms * r.size));
        let first = n(r.wait * 1000.0);
        let early = [[4.3, 11.9, 21.5, 34.7, 48.1], [6.1, 14.3, 25.9, 31.3, 52.7]].map(|all| all.iter().enumerate().map(|(k, ms)| (first + n(ms * r.size), 0.5 * 0.72f32.powi(k as i32) * if k % 2 == 0 { 1.0 } else { -1.0 })).collect::<Vec<_>>());
        let far = early.iter().flatten().map(|t| t.0).max().unwrap_or(1).max(first) + 1;
        Hall {
            wait: [Line::new(far), Line::new(far)],
            early,
            blur: [[4.7, 3.6, 12.7], [5.1, 3.9, 11.3]].map(|all| all.iter().map(|ms| Line::new(n(*ms))).collect()),
            lines: long.iter().map(|n| Line::new(*n)).collect(),
            keep: long.map(|n| 10f64.powf(-3.0 * n as f64 / RATE / r.rings) as f32),
            soft: [0.0; LINES],
            damp: 1.0 - (-std::f64::consts::TAU * r.damp / RATE).exp() as f32,
            low: [0.0; 2],
            much: 1.0,
        }
    }

    fn new(r: &Kind, much: f64) -> Hall {
        let mut h = Hall::bare(r);
        let all: f64 = (0..(r.rings * RATE) as usize).map(|i| h.wet([if i == 0 { 1.0 } else { 0.0 }; 2])).map(|s| (s[0] as f64).powi(2) + (s[1] as f64).powi(2)).sum::<f64>() / 2.0;
        Hall { much: (much / all.sqrt().max(1e-9)) as f32, ..Hall::bare(r) }
    }

    fn wet(&mut self, s: Pair) -> Pair {
        let mut input = [0.0; 2];
        let mut out = [0.0; 2];
        for c in 0..2 {
            self.wait[c].push(s[c]);
            out[c] = self.early[c].iter().map(|(n, g)| self.wait[c].ago(*n) * g).sum::<f32>();
            let mut v = self.wait[c].ago(self.early[c][0].0);
            for l in &mut self.blur[c] {
                let old = l.last();
                let new = v + old * 0.6;
                l.push(new);
                v = old - new * 0.6;
            }
            input[c] = v;
        }
        let mut ends = [0.0; LINES];
        for (k, e) in ends.iter_mut().enumerate() {
            self.soft[k] += (self.lines[k].last() - self.soft[k]) * self.damp;
            *e = self.soft[k] * self.keep[k];
        }
        let sum = ends.iter().sum::<f32>() * 2.0 / LINES as f32;
        for (k, e) in ends.iter().enumerate() {
            self.lines[k].push(input[k % 2] * 0.5 + e - sum);
            out[k % 2] += e * if k % 4 < 2 { 0.6 } else { -0.6 };
        }
        for c in 0..2 {
            self.low[c] += (out[c] - self.low[c]) * 0.012;
            out[c] -= self.low[c];
        }
        out
    }
}

pub struct Back {
    room: Option<Hall>,
    echo: Option<Echo>,
}

impl Back {
    pub fn run(&mut self, s: &mut Pair) {
        if let Some(e) = &mut self.echo {
            e.run(s);
        }
        if let Some(h) = &mut self.room {
            let w = h.wet(*s);
            (s[0], s[1]) = (s[0] + w[0] * h.much, s[1] + w[1] * h.much);
        }
    }
}

const PARTS: [(&str, f64, f64); 5] = [("under 150 Hz", 20.0, 150.0), ("150 to 500 Hz", 150.0, 500.0), ("0.5 to 2 kHz", 500.0, 2000.0), ("2 to 6 kHz", 2000.0, 6000.0), ("over 6 kHz", 6000.0, 20000.0)];

fn spectrum(data: &[Pair]) -> [f64; 5] {
    let (turn, win) = (Turn::new(WIDE), window());
    let mut sum = [0.0; 5];
    for part in data.chunks_exact(WIDE).take(400) {
        let (mut re, mut im) = split(part, &win);
        turn.run(&mut re, &mut im);
        for (k, p) in powers(&re, &im).iter().enumerate() {
            let hz = k as f64 * RATE / WIDE as f64;
            if let Some(i) = PARTS.iter().position(|b| (b.1..b.2).contains(&hz)) {
                sum[i] += *p as f64;
            }
        }
    }
    sum.map(|v| 10.0 * v.max(1e-9).log10())
}

fn gap(data: &[Pair]) -> f64 {
    let mut all: Vec<f64> = data.chunks_exact(960).map(|c| c.iter().flatten().map(|v| (*v as f64).powi(2)).sum::<f64>()).filter(|e| *e > 1e-12).map(|e| 10.0 * e.log10()).collect();
    all.sort_by(f64::total_cmp);
    if all.is_empty() { 0.0 } else { all[all.len() * 9 / 10] - all[all.len() / 12] }
}

fn high(data: &[Pair]) -> Option<f64> {
    let mut all = vec![];
    for c in data.chunks_exact(4096) {
        let x: Vec<f32> = c.iter().map(|s| s[0] + s[1]).collect();
        let own: f32 = x[..2048].iter().map(|v| v * v).sum();
        if own < 0.02 {
            continue;
        }
        let like = |lag: usize| { let (a, b) = (0..2048).fold((0.0, 1e-9), |(a, b), i| (a + x[i] * x[i + lag], b + x[i + lag] * x[i + lag])); a / (own * b).sqrt() };
        let of: Vec<f32> = (0..1000).map(|lag| if lag < 23 { 0.0 } else { like(lag) }).collect();
        let top = of.iter().copied().fold(0.0, f32::max);
        if top > 0.75 {
            all.extend((24..999).find(|l| of[*l] > top * 0.93 && of[*l] >= of[l - 1] && of[*l] >= of[l + 1]).map(|l| { let (a, b, c) = (of[l - 1] as f64, of[l] as f64, of[l + 1] as f64); RATE / (l as f64 + 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-9)) }));
        }
    }
    all.sort_by(f64::total_cmp);
    all.get(all.len() / 2).copied()
}

pub fn told(d: &Desk, before: &[Pair]) -> Vec<String> {
    let mut out = vec![];
    let only = |d: Desk| run(&d, before.to_vec());
    if !d.eq.is_empty() {
        let (a, b) = (spectrum(before), spectrum(&only(Desk { eq: d.eq.clone(), ..Desk::default() })));
        let said: Vec<String> = (0..5).filter(|i| a[*i] > -60.0 && (b[*i] - a[*i]).abs() >= 0.5).map(|i| format!("{} {:+.0} dB", PARTS[i].0, b[i] - a[i])).collect();
        out.push(format!("eq: {}", if said.is_empty() { "changes nothing that can be measured here".into() } else { said.join(", ") }));
    }
    if d.clean > 0.0 {
        let (a, b) = (gap(before), gap(&only(Desk { clean: d.clean, ..Desk::default() })));
        out.push(format!("clean: the pauses lie {b:.0} dB under the loud parts, {a:.0} dB before{}", if b - a < 3.0 { ". There is hardly a steady noise to take away" } else { "" }));
    }
    if d.pitch != 0.0 {
        let (a, b) = (high(before), high(&only(Desk { pitch: d.pitch, ..Desk::default() })));
        out.push(match (a, b) {
            (Some(a), Some(b)) => format!("pitch: {a:.0} Hz becomes {b:.0} Hz"),
            _ => format!("pitch: {:+} semitones, no clear tone to measure", d.pitch),
        });
    }
    if let Some((k, _)) = d.room {
        let (rings, under) = Desk { room: d.room, ..Desk::default() }.rings();
        out.push(format!("room {}: rings for {rings:.1} s, {under:.0} dB under the sound itself", ROOMS[k].name));
    }
    if let Some((far, much)) = d.echo {
        let (rings, _) = Desk { echo: d.echo, ..Desk::default() }.rings();
        out.push(format!("echo: comes back after {far:.2} s, {:.0} dB softer each time, heard for {rings:.1} s", -20.0 * much.log10()));
    }
    if !d.level.is_empty() {
        let low = d.level.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        out.push(format!("volume over time: {}", if low > 0.0 { format!("{:.0} dB between loudest and softest", -20.0 * low.log10()) } else { "down to silence".into() }));
    }
    out
}

impl Desk {
    fn rings(&self) -> (f64, f64) {
        let Some(mut b) = self.back() else { return (0.0, f64::INFINITY) };
        let mut one = |v: f32| { let mut s = [v; 2]; b.run(&mut s); ((s[0] - v) as f64).powi(2) + ((s[1] - v) as f64).powi(2) };
        let all: Vec<f64> = (0..((self.tail() + 1.0) * RATE) as usize).map(|i| one(if i == 0 { 1.0 } else { 0.0 })).collect();
        let sum: f64 = all.iter().sum();
        let mut left = sum;
        let fall = |deep: f64, left: &mut f64, from: usize| all[from..].iter().position(|e| { *left -= e; *left < sum * deep }).map_or(all.len(), |i| i + from + 1);
        let a = fall(10f64.powf(-0.5), &mut left, 0);
        let b = fall(10f64.powf(-2.5), &mut left, a.min(all.len()));
        ((b - a) as f64 / RATE * 3.0, -10.0 * (sum / 2.0).max(1e-12).log10())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, long: f64, much: f64) -> Vec<Pair> {
        (0..(long * RATE) as usize).map(|i| [((i as f64 / RATE * hz * std::f64::consts::TAU).sin() * much) as f32; 2]).collect()
    }

    fn desk(all: &[(&str, &str)]) -> Desk {
        *Desk::read(&|k| all.iter().find(|a| a.0 == k).map(|a| a.1.to_string())).unwrap().unwrap()
    }

    fn level(data: &[Pair]) -> f64 {
        10.0 * (data.iter().map(|s| (s[0] as f64).powi(2)).sum::<f64>() / data.len() as f64).max(1e-20).log10()
    }

    #[test]
    fn an_equaliser_changes_the_places_it_names_by_the_db_it_names() {
        let change = |eq: &str, hz: f64| { let d = tone(hz, 1.0, 0.1); let before = level(&d[24000..]); level(&run(&desk(&[("eq", eq)]), d)[24000..]) - before };
        for (eq, hz, want) in [("1kHz +6", 1000.0, 6.0), ("1kHz +6", 60.0, 0.0), ("below 200 -9", 40.0, -9.0), ("below 200 -9", 4000.0, 0.0), ("above 5kHz +4", 14000.0, 4.0), ("above 5kHz +4", 300.0, 0.0), ("below 300 off", 300.0, -3.0), ("below 300 off", 75.0, -48.0), ("above 2k off", 200.0, 0.0), ("above 2k off", 8000.0, -48.0)] {
            assert!((change(eq, hz) - want).abs() < if want < -40.0 { 4.0 } else { 1.6 }, "{eq} at {hz}: {} and not {want}", change(eq, hz));
        }
    }

    #[test]
    fn a_pitch_moves_the_tone_and_keeps_the_length() {
        for (half, want) in [(12.0, 440.0), (-5.0, 164.8), (3.0, 261.6), (12.0, 880.0), (3.0, 523.2)] {
            let from = if want > 500.0 { 440.0 } else { 220.0 };
            let out = run(&desk(&[("pitch", &half.to_string())]), tone(from, 2.0, 0.3));
            let got = high(&out).unwrap();
            assert!(out.len() == 96000 && (got / want - 1.0).abs() < 0.02 && (level(&out[9600..86400]) - level(&tone(220.0, 1.0, 0.3))).abs() < 1.5, "{half}: {got} {} {}", out.len(), level(&out[9600..86400]));
        }
    }

    #[test]
    fn steady_noise_goes_and_the_voice_stays() {
        let mut seed = 7u32;
        let mut noise = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / 8388608.0 - 1.0 };
        let data: Vec<Pair> = tone(300.0, 6.0, 0.3).into_iter().enumerate().map(|(i, s)| { let on = if i / 24000 % 2 == 0 { 1.0 } else { 0.0 }; let n = noise() * 0.02; [s[0] * on + n; 2] }).collect();
        let out = run(&desk(&[("clean", "0.8")]), data.clone());
        let part = |d: &[Pair], half: usize| level(&d[half * 24000 + 6000..half * 24000 + 20000]);
        assert_eq!(out.len(), data.len());
        assert!(part(&out, 5) < part(&data, 5) - 15.0, "{} {}", part(&data, 5), part(&out, 5));
        assert!((part(&out, 6) - part(&data, 6)).abs() < 0.7, "{} {}", part(&data, 6), part(&out, 6));
    }

    #[test]
    fn every_room_rings_as_long_as_it_says_and_as_loud_as_asked() {
        for r in &ROOMS {
            let (rings, under) = desk(&[("room", &format!("{} 0.5", r.name))]).rings();
            assert!((rings / r.rings - 1.0).abs() < 0.35 && (under - 6.0).abs() < 1.0, "{}: {rings} {under}", r.name);
        }
        let (rings, _) = desk(&[("echo", "0.25s 0.5")]).rings();
        assert!((rings - 2.5).abs() < 0.6, "{rings}");
    }

    #[test]
    fn a_volume_over_time_is_read_and_scaled() {
        let (most, level) = volume("0.4 0s, 0.1 2s, 0.1 5s, 0.4 6s").unwrap();
        let d = Desk::with(None, level).unwrap();
        assert!(most == 0.4 && (d.at(1.0) - 0.625).abs() < 1e-9 && d.at(3.0) == 0.25 && d.at(60.0) == 1.0);
        assert_eq!(scaled("0.4 0s, 0.1 2s", 0.5).unwrap(), "0.2 0s, 0.05 2s");
        assert!(volume("0.4 3s, 0.1 2s").is_err() && volume("loud").is_err() && volume("5").is_err());
    }
}
