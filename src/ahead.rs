use super::chipdata::*;
use super::*;
use serde_json::json;
use std::{cell::RefCell, sync::OnceLock};

pub const SOURCE: &str = include_str!("shared.wgsl");
pub const SLOTS: usize = 1;
const MOST: usize = 4_400_000;
const ROOM: usize = 1 << 19;
const FULL: usize = 3 << 20;

#[derive(Default)]
struct Page {
    edge: usize,
    most: usize,
    room: usize,
    sizes: [usize; 7],
    held: Held,
    skins: usize,
    gone: Vec<usize>,
    sent: Vec<usize>,
    open: bool,
    turn: usize,
    back: Vec<Vec<u8>>,
    ask: Option<Ask>,
}

struct Ask {
    skins: usize,
    text: String,
    _lent: Vec<Vec<u8>>,
    end: usize,
    strips: usize,
    clears: bool,
    last: Option<After>,
}

struct After {
    size: (usize, usize),
    glow: Option<f32>,
    soft: Option<super::super::lens::Focus>,
}

thread_local!(static PAGE: RefCell<Page> = RefCell::default());

#[derive(Default)]
pub struct Skins(OnceLock<Fixed>);

struct Fixed {
    id: usize,
    first: Vec<u32>,
    mats_at: u32,
}

impl Drop for Fixed {
    fn drop(&mut self) {
        let _ = PAGE.try_with(|p| p.try_borrow_mut().map(|mut p| p.gone.push(self.id)));
    }
}

pub fn here(edge: usize, most: usize) {
    let gone = PAGE.with_borrow_mut(|p| std::mem::replace(p, Page { edge, most, room: ROOM, skins: p.skins, ..Default::default() }));
    drop(gone);
}

pub fn ready() -> bool {
    PAGE.with_borrow(|p| p.edge > 0)
}

pub fn open() -> bool {
    PAGE.with_borrow(|p| p.open)
}

pub fn round(on: bool) -> Option<String> {
    PAGE.with_borrow_mut(|p| {
        (p.open, p.turn) = (on, 0);
        if on {
            p.ask = None;
        }
        p.ask.as_ref().map(|a| a.text.clone())
    })
}

pub fn anew() {
    PAGE.with_borrow_mut(|p| {
        p.back.clear();
        if p.ask.take().is_some() {
            (p.held, p.sizes) = Default::default();
        }
    });
}

pub fn answered(view: Vec<u8>) -> Option<Vec<u8>> {
    PAGE.with_borrow_mut(|p| {
        let a = p.ask.take()?;
        if !p.sent.contains(&a.skins) {
            p.sent.push(a.skins);
        }
        let deepest = if a.clears { (a.end..a.end + a.strips).map(|i| word(&view, i)).max().unwrap_or(0) } else { 0 };
        if deepest > p.room {
            p.room = (deepest + deepest / 4).min(FULL.max(deepest));
        } else {
            if let Some(After { size, glow, soft }) = a.last {
                let mut d = drawn(&view, size, glow.is_some(), a.end);
                if let Some(k) = glow {
                    super::super::bloom(&mut d.out, &d.kept, d.halo, [size.0, size.1, size.0.div_ceil(8), size.1.div_ceil(8)], k);
                }
                if let Some(l) = soft {
                    super::super::lens::soften(&mut d.out, &d.deep, size.0, size.1, &l);
                }
                return Some(d.out);
            }
            p.back.push(view);
        }
        None
    })
}

pub fn told() -> Result<String, String> {
    if ready() { Ok("the graphics chip of the browser".into()) } else { Err("the browser gave no graphics chip".into()) }
}

pub fn broken() -> bool {
    false
}

pub fn separate() -> bool {
    false
}

pub fn settled() -> Option<bool> {
    None
}

pub fn settle(_: bool) {}

pub fn spent() -> [f64; 3] {
    [0.0; 3]
}

pub fn size(_: usize, _: usize, _: usize) -> (usize, usize) {
    (0, 0)
}

pub fn share(_: usize) {}

pub fn held() -> [usize; 2] {
    [0; 2]
}

fn blank(job: &Job) -> Drawn {
    let (px, small) = (job.w * job.h, job.w.div_ceil(8) * job.h.div_ceil(8));
    let glow = job.glowing as usize;
    Drawn { out: vec![0; px * 4], kept: vec![0; px * glow], halo: vec![[0.0; 3]; small * glow], deep: vec![0.0; px * job.deep as usize] }
}

pub(in super::super) fn draw(world: &World, job: &Job) -> Option<Drawn> {
    let skins = world.skins.shared.0.get_or_init(|| {
        let Baked { first, mats_at, .. } = baked(world);
        let id = PAGE.with_borrow_mut(|p| {
            p.skins += 1;
            p.skins
        });
        Fixed { id, first, mats_at }
    });
    PAGE.with_borrow_mut(|p| {
        let turn = p.turn;
        p.turn += 1;
        if let Some(view) = p.back.get(turn) {
            return Some(drawn(view, (job.w, job.h), job.glowing, view.len() / 4 - strips(job, p.edge, MOST, 4).each.len()));
        }
        if p.ask.is_none() {
            p.ask = Some(asked(p, world, job, skins)?);
        }
        Some(blank(job))
    })
}

fn asked(p: &mut Page, world: &World, job: &Job, skins: &Fixed) -> Option<Ask> {
    if job.w * job.ss > p.edge || 8 * job.ss > p.edge {
        return None;
    }
    let (cut, parts) = (strips(job, p.edge, MOST, 4), parts(world, job));
    let (most, sizes) = (p.most, &mut p.sizes);
    let mut hold = |k: usize, bytes: usize| {
        if sizes[k] >= bytes && sizes[k] > 0 {
            return Some(false);
        }
        if bytes > most {
            return None;
        }
        sizes[k] = (bytes + bytes / 4).max(256).next_multiple_of(65536).min(most / 16 * 16);
        Some(true)
    };
    let Laid { loads, scenes, words, panes } = laid(world, job, parts, skins.mats_at, p.room, &cut, &mut p.held, &mut hold)?;
    let new = (!p.sent.contains(&skins.id)).then(|| raw(&baked(world).all).to_vec());
    let nodes = 1 + job.w * job.ss * cut.tall * job.ss;
    let lists = if parts.clears > 0 { nodes + p.room * 2 } else { 2 + job.w * cut.tall * (job.ss * job.ss - 1) }.max(64) * 4;
    if lists > most || new.as_ref().is_some_and(|n| n.len() > most) {
        return None;
    }
    let one = std::mem::size_of::<GTri>();
    let mut tris = vec![0u8; job.subs.len() * one];
    tris_into(world, job, &skins.first, parts, |at, g| tris[at * one..(at + 1) * one].copy_from_slice(raw(&[g])));
    let mut lent = vec![tris, raw(&scenes).to_vec()];
    let mut put = vec![json!([TRIS, 0, lent[0].as_ptr() as usize, lent[0].len()])];
    for (k, at, x) in &loads {
        if !x.bytes().is_empty() {
            lent.push(x.bytes().to_vec());
            put.push(json!([k, at, lent[lent.len() - 1].as_ptr() as usize, x.bytes().len()]));
        }
    }
    let skin = new.map(|n| {
        lent.push(n);
        json!([lent[lent.len() - 1].as_ptr() as usize, lent[lent.len() - 1].len()])
    });
    let gone = std::mem::take(&mut p.gone);
    p.sent.retain(|id| !gone.contains(id));
    let text = json!({
        "w": job.w, "h": job.h, "ss": job.ss, "span": cut.span, "tall": cut.tall, "strips": cut.each,
        "plain": parts.plain, "holes": parts.holes, "panes": panes, "clears": parts.clears, "clearsAt": parts.plain + parts.holes + parts.panes,
        "glow": job.glowing, "words": words, "nodes": nodes, "lists": lists, "sizes": p.sizes, "put": put,
        "scenes": [lent[1].as_ptr() as usize, lent[1].len()], "id": skins.id, "skin": skin, "gone": gone,
    });
    Some(Ask { skins: skins.id, text: text.to_string(), _lent: lent, end: words, strips: cut.each.len(), clears: parts.clears > 0, last: job.last.then(|| After { size: (job.w, job.h), glow: job.glowing.then(|| 1.0 - 0.6 * job.bright.min(1.0)), soft: job.soft.copied() }) })
}
