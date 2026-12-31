use crate::{film::GIVEN, tint::Planes};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
};
use vello_cpu::Pixmap;

const KEYS: usize = 15;
pub const FILE: &str = "clips/known.json";

#[derive(Default)]
struct Book {
    home: PathBuf,
    known: BTreeMap<String, Value>,
}

type Reel = (Vec<u8>, Vec<u8>, Vec<(usize, usize, bool)>);
type Frames = BTreeMap<(u64, usize), Arc<Pixmap>>;

thread_local! {
    static BOOK: RefCell<Option<Book>> = const { RefCell::new(None) };
    static READ: RefCell<Option<BTreeMap<String, Value>>> = const { RefCell::new(None) };
    static HANDED: RefCell<Frames> = const { RefCell::new(BTreeMap::new()) };
}

fn plain(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/").trim_start_matches("./").to_string()
}

pub fn away() -> bool {
    GIVEN.with_borrow(Option::is_some)
}

pub fn write(home: &Path) {
    BOOK.set(Some(Book { home: home.to_path_buf(), known: BTreeMap::new() }));
}

pub fn written() -> BTreeMap<String, Value> {
    BOOK.take().map_or(BTreeMap::new(), |b| b.known)
}

pub fn anew() {
    READ.set(None);
    HANDED.with_borrow_mut(BTreeMap::clear);
}

fn told(key: &str) -> Option<Value> {
    READ.with_borrow_mut(|r| {
        let known = r.get_or_insert_with(|| GIVEN.with_borrow(|g| g.as_ref()?.get(FILE).and_then(|b| serde_json::from_slice(b).ok())).unwrap_or_default());
        known.get(key).cloned()
    })
}

pub fn has(src: &str) -> bool {
    told(&format!("file|{}", plain(Path::new(src)))).is_some()
}

pub fn ask(kind: &str, file: &Path, more: &str, make: impl FnOnce() -> Value) -> Value {
    if away() {
        return told(&format!("{kind}|{}|{more}", plain(file))).unwrap_or(Value::Null);
    }
    let v = make();
    BOOK.with_borrow_mut(|b| {
        if let Some(b) = b {
            let name = plain(file.strip_prefix(&b.home).unwrap_or(file));
            let key = format!("{kind}|{name}|{more}");
            if b.known.get(&key).is_none_or(|o| o["frames"].as_u64() <= v["frames"].as_u64()) {
                b.known.insert(key, v.clone());
            }
            b.known.insert(format!("file|{name}"), json!(true));
        }
    });
    v
}

pub fn shown(p: &Planes, veil: Option<&Planes>, (w, h): (u16, u16)) -> Pixmap {
    let mut map = Pixmap::new(w, h);
    crate::tint::tint(p, veil, w as usize, map.data_as_u8_slice_mut());
    map.set_may_have_transparency(veil.is_some());
    map
}

pub fn handed(tag: u64, i: usize) -> Option<Arc<Pixmap>> {
    HANDED.with_borrow(|h| h.get(&(tag, i)).cloned())
}

pub fn keep(wanted: &[(u64, usize)]) {
    HANDED.with_borrow_mut(|h| h.retain(|k, _| wanted.contains(k)));
}

pub fn sent(tag: u64) -> bool {
    told("");
    let name = format!("{tag:x}");
    READ.with_borrow(|r| r.iter().flatten().any(|(k, v)| k.starts_with("clip|") && v["tag"] == name.as_str()))
}

fn planes<'a>(data: &'a [u8], v: &Value) -> Option<Planes<'a>> {
    let n = |v: &Value| v.as_u64().map(|n| n as usize);
    let part = |k: &str| Some((data.get(n(&v[k][0])?..)?, n(&v[k][1])?));
    Some(Planes { size: (n(&v["size"][0])?, n(&v["size"][1])?), light: part("light")?, blue: part("blue")?, red: part("red")?, step: n(&v["step"])?, full: v["full"].as_bool()? })
}

pub fn received(name: &str, i: usize, data: &[u8], v: &Value) -> Option<()> {
    let tag = u64::from_str_radix(name, 16).ok()?;
    told("");
    let size = READ.with_borrow(|r| r.iter().flatten().find(|(k, v)| k.starts_with("clip|") && v["tag"] == name).map(|(_, v)| v["size"].clone()))?;
    let (w, h) = (size[0].as_u64()? as u16, size[1].as_u64()? as u16);
    let veil = if v["veil"].is_null() { None } else { Some(planes(data, &v["veil"])?) };
    let map = shown(&planes(data, &v["look"])?, veil.as_ref(), (w, h));
    HANDED.with_borrow_mut(|h| h.insert((tag, i), Arc::new(map)));
    Some(())
}

pub fn reel(data: &[u8]) -> Option<Reel> {
    let mut starts: Vec<(usize, usize)> = data.windows(3).enumerate().filter(|(_, w)| *w == [0, 0, 1]).map(|(i, _)| (if i > 0 && data[i - 1] == 0 { i - 1 } else { i }, i + 3)).collect();
    starts.push((data.len(), data.len()));
    let (mut out, mut table, mut sets) = (vec![], vec![], [vec![], vec![]]);
    let mut key = false;
    let mut from = 0;
    for pair in starts.windows(2) {
        let unit = &data[pair[0].1..pair[1].0];
        let Some(kind) = unit.first().map(|b| b & 31) else { continue };
        match kind {
            9 => {
                if out.len() > from {
                    table.push((from, out.len() - from, key));
                }
                (from, key) = (out.len(), false);
            }
            7 | 8 => {
                let s = &mut sets[kind as usize - 7];
                if s.is_empty() {
                    s.extend_from_slice(unit);
                }
            }
            1..=5 => {
                key |= kind == 5;
                out.extend((unit.len() as u32).to_be_bytes());
                out.extend_from_slice(unit);
            }
            _ => {}
        }
    }
    if out.len() > from {
        table.push((from, out.len() - from, key));
    }
    let [sps, pps] = sets;
    if sps.len() < 4 || pps.is_empty() || !table.first().is_some_and(|t| t.2) {
        return None;
    }
    let mut head = vec![1, sps[1], sps[2], sps[3], 0xff, 0xe1];
    head.extend((sps.len() as u16).to_be_bytes());
    head.extend(&sps);
    head.push(1);
    head.extend((pps.len() as u16).to_be_bytes());
    head.extend(&pps);
    if [100, 110, 122, 144].contains(&sps[1]) {
        head.extend([0xfd, 0xf8, 0xf8, 0]);
    }
    Some((head, out, table))
}

fn encoded(size: (usize, usize), fps: f64, frames: usize, look: &str, picture: &dyn Fn(usize) -> Result<Vec<u8>, String>) -> Result<Reel, String> {
    let filter = "scale=in_range=pc:out_range=tv:out_color_matrix=bt709:flags=accurate_rnd+full_chroma_int+lanczos,format=yuv420p,setsar=1,setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709";
    let mut run = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-f", "rawvideo", "-pix_fmt", look, "-s", &format!("{}x{}", size.0, size.1), "-r", &fps.to_string(), "-i", "pipe:0", "-an", "-vf", filter])
        .args(["-c:v", "libx264", "-preset", "medium", "-crf", "20", "-profile:v", "high", "-bf", "0", "-g", &KEYS.to_string(), "-keyint_min", "1", "-x264-params", "aud=1:ref=2:sliced-threads=0", "-f", "h264", "pipe:1"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "ffmpeg was not found")?;
    let (mut to, mut from) = (run.stdin.take().ok_or("ffmpeg did not start")?, run.stdout.take().ok_or("ffmpeg did not start")?);
    let read = std::thread::spawn(move || {
        let mut all = vec![];
        from.read_to_end(&mut all).map(|_| all)
    });
    for i in 0..frames {
        if to.write_all(&picture(i)?).is_err() {
            break;
        }
    }
    drop(to);
    let all = read.join().ok().and_then(Result::ok).unwrap_or_default();
    let end = run.wait_with_output().map_err(|e| e.to_string())?;
    let r = reel(&all).filter(|r| r.2.len() == frames);
    r.ok_or_else(|| format!("the clip could not be written for the page. ffmpeg with libx264 is needed: {}", String::from_utf8_lossy(&end.stderr).lines().last().unwrap_or("no word from ffmpeg")))
}

pub fn pack(known: &BTreeMap<String, Value>, to: &Path) -> Result<BTreeMap<String, Value>, String> {
    let mut out = BTreeMap::new();
    let failed = |e: std::io::Error| format!("can't write the clips of the page: {e}");
    if to.join("1.h264").exists() && !to.join("known.json").exists() {
        return Err(format!("{} already holds clips that postyframes did not write, and the page would write over them. Give -o another folder", to.display()));
    }
    std::fs::create_dir_all(to).map_err(failed)?;
    for v in known.iter().filter(|k| k.0.starts_with("clip|") && !k.1.is_null()).map(|k| k.1) {
        let tag = v["tag"].as_str().unwrap_or("").to_string();
        if out.contains_key(&tag) {
            continue;
        }
        let dir = PathBuf::from(v["dir"].as_str().unwrap_or(""));
        let (frames, through) = (v["frames"].as_u64().unwrap_or(1) as usize, v["through"] == true);
        let (w, h) = (v["size"][0].as_u64().unwrap_or(2) as usize, v["size"][1].as_u64().unwrap_or(2) as usize);
        let (wide, high) = (w.next_multiple_of(2), h.next_multiple_of(2));
        let whole = |i: usize, veil: bool| {
            let p = crate::clip::frame(&dir, u64::from_str_radix(&tag, 16).unwrap_or(0), i);
            if (p.width() as usize, p.height() as usize) != (w, h) {
                return Err(format!("picture {i} of a clip can't be read"));
            }
            let px = p.data();
            Ok((0..high).flat_map(|y| (0..wide).map(move |x| px[y.min(h - 1) * w + x.min(w - 1)])).flat_map(|c| if veil { [c.a; 3] } else { [c.r, c.g, c.b] }).collect::<Vec<u8>>())
        };
        let n = out.len() + 1;
        let put = |name: String, veil: bool| {
            let (head, data, table) = encoded((wide, high), v["rate"].as_f64().unwrap_or(30.0), frames, "rgb24", &|i| whole(i, veil))?;
            std::fs::write(to.join(&name), &data).map_err(failed)?;
            let codec = format!("avc1.{:02x}{:02x}{:02x}", head[1], head[2], head[3]);
            Ok::<_, String>(json!({"file": format!("clips/{name}"), "codec": codec, "head": crate::bare::base64(&head), "sizes": table.iter().map(|t| t.1).collect::<Vec<_>>(), "keys": table.iter().enumerate().filter(|t| t.1.2).map(|t| t.0).collect::<Vec<_>>()}))
        };
        let look = put(format!("{n}.h264"), false)?;
        let veil = if through {
            put(format!("{n}-veil.h264"), true)?
        } else {
            let _ = std::fs::remove_file(to.join(format!("{n}-veil.h264")));
            Value::Null
        };
        out.insert(tag.clone(), json!({"size": [wide, high], "rate": v["rate"], "look": look, "veil": veil}));
    }
    (out.len() + 1..).map(|n| [to.join(format!("{n}.h264")), to.join(format!("{n}-veil.h264"))]).take_while(|f| f[0].is_file()).flatten().for_each(|f| {
        let _ = std::fs::remove_file(f);
    });
    let mine: BTreeMap<&String, Value> = known.iter().map(|(k, v)| {
        let mut v = v.clone();
        if let Some(o) = v.as_object_mut() {
            o.remove("dir");
        }
        (k, v)
    }).collect();
    std::fs::write(to.join("known.json"), json!(mine).to_string()).map_err(failed)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planes_become_the_colours_they_were_made_of() {
        for (rgb, l, u, v) in [([255u8, 255, 255], 235u8, 128u8, 128u8), ([0, 0, 0], 16, 128, 128), ([255, 0, 0], 63, 102, 240), ([0, 255, 0], 173, 42, 26), ([0, 0, 255], 32, 240, 118)] {
            let (light, blue, red) = ([l; 16], [u; 4], [v; 4]);
            let p = Planes { size: (4, 4), light: (&light, 4), blue: (&blue, 2), red: (&red, 2), step: 1, full: false };
            let map = shown(&p, None, (4, 4));
            assert!(map.data().iter().all(|c| [c.r, c.g, c.b].iter().zip(&rgb).all(|(a, b)| a.abs_diff(*b) <= 3) && c.a == 255), "{rgb:?} {:?}", map.data()[5]);
            let both: Vec<u8> = [u, v].repeat(4);
            let q = Planes { size: (4, 4), light: (&light, 4), blue: (&both, 4), red: (&both[1..], 4), step: 2, full: false };
            assert!(shown(&q, None, (4, 4)).data() == map.data());
            let half = [126u8; 16];
            let veil = Planes { size: (4, 4), light: (&half, 4), blue: (&blue, 2), red: (&red, 2), step: 1, full: false };
            assert!(shown(&p, Some(&veil), (4, 4)).data().iter().all(|c| c.a.abs_diff(128) < 2 && c.r <= c.a && c.g <= c.a && c.b <= c.a));
        }
    }

    #[test]
    fn a_stream_is_told_picture_by_picture() {
        let unit = |b: &[u8]| [&[0, 0, 0, 1][..], b].concat();
        let data = [unit(&[9, 16]), unit(&[0x67, 100, 0, 40, 9]), unit(&[0x68, 7, 7]), unit(&[0x65, 1, 2, 3]), unit(&[9, 48]), unit(&[0x41, 5]), unit(&[0x41, 6]), unit(&[9, 48]), unit(&[0x41, 8, 8])].concat();
        let (head, out, table) = reel(&data).unwrap();
        assert_eq!(table, [(0, 8, true), (8, 12, false), (20, 7, false)]);
        assert_eq!(&out[..8], [0, 0, 0, 4, 0x65, 1, 2, 3]);
        assert_eq!(&head[..13], [1, 100, 0, 40, 0xff, 0xe1, 0, 5, 0x67, 100, 0, 40, 9]);
        assert_eq!(&head[13..], [1, 0, 3, 0x68, 7, 7, 0xfd, 0xf8, 0xf8, 0]);
        assert!(reel(&unit(&[0x41, 5])).is_none());
    }
}
