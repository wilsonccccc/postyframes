use crate::voice::{piece, store};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tinyasr::{Models, Transcription, lid};

pub const RATE: usize = 16000;
const LATE: f64 = 0.05;
const BEAM: usize = 4;
const TRUST: f32 = 2.0;

const HOME: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models";
const PAUSES: Part = Part { name: "silero_vad.onnx", size: 1_936_861, sum: "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13" };
const NAMES: Part = Part { name: "tinylid.bin", size: 3_877_996, sum: "40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876" };
const PARTS: [Part; 38] = [
    Part { name: "en-es-it-pt", size: 32_201_841, sum: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20" },
    Part { name: "fr-de", size: 32_274_593, sum: "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226" },
    Part { name: "en-ru-uk", size: 33_400_935, sum: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53" },
    Part { name: "am", size: 36_730_123, sum: "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827" },
    Part { name: "ar", size: 31_288_180, sum: "ab77dcb6a17fd2b4b0d0ecf1534f6b1147ab28dbabcd6e5a4c4340bdd5eeb4e3" },
    Part { name: "be", size: 36_771_925, sum: "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744" },
    Part { name: "bg-sr-hr-bs-sl-mk", size: 36_792_910, sum: "5a0818f88129b4ca15a6e5684901329a056661d9b8b8025d69ac8bb242d9d189" },
    Part { name: "bn", size: 35_834_382, sum: "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791" },
    Part { name: "el", size: 35_845_004, sum: "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361" },
    Part { name: "fa", size: 35_815_690, sum: "88dce8f9af55e337f325834222808017fe5764a35e5a8ac52375b4779808e71f" },
    Part { name: "he", size: 37_799_563, sum: "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365" },
    Part { name: "hi-mr-ur", size: 31_845_582, sum: "e3e961db0dfb0fc7508b70015280a1e7aae97d5a458840ca08b7d475e59a94ed" },
    Part { name: "hu-fi-et", size: 37_774_766, sum: "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353" },
    Part { name: "id-ms", size: 31_307_736, sum: "5f4dc3a9a59b4ffbac3dfcef3cbd487c1859cb3967f38c1400e7a85230ae7eac" },
    Part { name: "ja", size: 38_764_152, sum: "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7" },
    Part { name: "ka-hy", size: 36_813_389, sum: "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b" },
    Part { name: "kk-ky", size: 37_766_858, sum: "9af0bc3bb49824d7c5e02a9f81118b19d5d8984af75479a8ab18e8e0ccc7bd12" },
    Part { name: "ko", size: 37_771_646, sum: "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0" },
    Part { name: "ku", size: 36_787_158, sum: "142e1985f19571e75761fecd7d40d27d67f6c21090e4245cdebbb28205b08ae8" },
    Part { name: "lt-lv", size: 36_807_639, sum: "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991" },
    Part { name: "mn", size: 36_715_471, sum: "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295" },
    Part { name: "my", size: 35_838_550, sum: "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce" },
    Part { name: "nl-sv-no-da-is-af", size: 38_278_216, sum: "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234" },
    Part { name: "pl-cs-sk", size: 31_813_763, sum: "66ecf9a7b787e9dc77e8b1eb56357e38f309101ea8c531825b34961f8da891fd" },
    Part { name: "ro-sq", size: 36_809_390, sum: "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91" },
    Part { name: "ta-te-kn-ml", size: 38_749_394, sum: "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853" },
    Part { name: "tg", size: 36_742_394, sum: "362f72d70df36b7c7dfeb78b440165d2c3035468dcb39eed0997aa371ebe2f69" },
    Part { name: "th-lo", size: 36_804_870, sum: "0293cfe94a3a344c308365e348570427d6436f7bcc737da961d69eedc4c2b7d8" },
    Part { name: "tk", size: 36_778_359, sum: "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967" },
    Part { name: "tr-az", size: 31_313_496, sum: "8c24de3262e4615cb0734a32be7ebf9e48eaddf60d9a9bfd4f95d16bb0691a78" },
    Part { name: "tt-ba", size: 37_754_681, sum: "3417ec872ce7cd9fff0935534a01d788d05b66d5c3e1b6c84f2b46d020442052" },
    Part { name: "uz", size: 34_192_838, sum: "28593eb4d94907077162a508c3953913e25ee1ae7e1c49888812e86e4a955546" },
    Part { name: "vi", size: 36_794_068, sum: "57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe" },
    Part { name: "yue", size: 39_728_127, sum: "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e" },
    Part { name: "zh", size: 37_248_428, sum: "533cd1ccf30fc6f4e0308dfa81f80f0323bacc51a927c1850a24e7a8e176bb59" },
    Part { name: "en-fa", size: 30_111_631, sum: "026ec5da9f9eede7619f2c18e1fe2766a389dd6368f998572d2edc7cb9e36411" },
    Part { name: "en-km", size: 30_127_841, sum: "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590" },
    Part { name: "gu-bn-pa-si-or-as", size: 38_290_793, sum: "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d" },
];

pub struct Part {
    name: &'static str,
    size: u64,
    sum: &'static str,
}

impl Part {
    fn file(&self) -> Result<PathBuf, String> {
        Ok(store()?.join("voice").join("ears").join(if self.name.contains('.') { self.name.to_string() } else { format!("{}.tzf", self.name) }))
    }

    fn here(&self) -> bool {
        self.file().is_ok_and(|f| f.is_file())
    }

    fn bring(&self) -> Result<PathBuf, String> {
        let file = self.file()?;
        if file.is_file() {
            return Ok(file);
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
        let packed = file.with_file_name(format!("{name}.gz"));
        piece(&packed, &format!("{HOME}/{name}.gz"), self.size, self.sum)?;
        let part = file.with_file_name(format!("{name}.{}.new", std::process::id()));
        let open = std::fs::File::open(&packed).map_err(|e| e.to_string())?;
        let made = std::fs::File::create(&part).and_then(|mut to| std::io::copy(&mut flate2::read::GzDecoder::new(open), &mut to));
        if let Err(e) = made.and_then(|_| std::fs::rename(&part, &file)) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{} could not be unpacked: {e}", packed.display()));
        }
        let _ = std::fs::remove_file(&packed);
        Ok(file)
    }

    fn langs(&self) -> impl Iterator<Item = &'static str> {
        self.name.split('-')
    }
}

fn part(lang: &str) -> Option<&'static Part> {
    let code = lang.split(['-', '_']).next().unwrap_or(lang);
    PARTS.iter().find(|p| p.langs().any(|l| l == code))
}

pub fn languages() -> Vec<&'static str> {
    let mut all: Vec<&str> = PARTS.iter().flat_map(Part::langs).collect();
    all.sort();
    all.dedup();
    all
}

pub fn knows(lang: &str) -> bool {
    part(lang).is_some()
}

fn needs(lang: Option<&str>) -> Vec<&'static Part> {
    match lang {
        Some(l) => part(l).into_iter().chain([&PAUSES]).collect(),
        None => vec![&PAUSES, &NAMES],
    }
}

pub fn ready(lang: Option<&str>) -> bool {
    needs(lang).iter().all(|p| p.here())
}

pub fn missing(lang: Option<&str>) -> u64 {
    needs(lang).iter().filter(|p| !p.here()).map(|p| p.size).sum::<u64>().div_ceil(1_000_000)
}

pub fn fetch(lang: Option<&str>) -> Result<(), String> {
    needs(lang).iter().try_for_each(|p| p.bring().map(|_| ()))
}

pub fn run(jobs: &[Value], fetches: bool) -> Result<(), String> {
    let cores = crate::room::cores(std::thread::available_parallelism().map_or(1, |n| n.get())).min(6);
    let mut open: Option<(&str, Ears)> = None;
    for job in jobs {
        let words = |k: &str| job[k].as_str().ok_or(format!("no {k}"));
        let sound = sound(Path::new(words("sound")?), words("media")?)?;
        let lang = match job["language"].as_str() {
            Some(l) => l.to_string(),
            None => spoken(&sound, &NAMES.bring()?, &PAUSES.bring()?, &languages(), cores)?,
        };
        let p = part(&lang).ok_or(format!("the language {lang} is not known"))?;
        if !p.here() && !fetches {
            return Err(format!("it speaks \"{lang}\", and the part that hears this language is not on this computer yet. `postyframes fetch voice hearing-{lang}` brings it, once, about {} MB", missing(Some(&lang))));
        }
        if open.as_ref().is_none_or(|o| o.0 != p.name) {
            open = Some((p.name, Ears::open(&p.bring()?, &PAUSES.bring()?, cores)?));
        }
        let Some((_, ears)) = &open else { continue };
        let found = ears.work(&sound, &lang, job)?;
        let to = Path::new(words("json")?);
        to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(to, found.to_string())).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub type Said = (String, f64, f64);

pub struct Ears {
    models: Models,
}

pub fn sound(file: &Path, media: &str) -> Result<Vec<f32>, String> {
    let o = Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe", "-format_whitelist", media, "-i"])
        .arg(file)
        .args(["-vn", "-f", "f32le", "-ac", "1", "-ar", &RATE.to_string(), "-"])
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "ffmpeg was not found")?;
    Ok(o.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

pub fn spoken(sound: &[f32], names: &Path, vad: &Path, among: &[&str], cores: usize) -> Result<String, String> {
    let mut m = lid::Model::from_file(names)?;
    m.set_vad(&std::fs::read(vad).map_err(|e| e.to_string())?)?;
    m.set_threads(cores);
    m.detect(&sound[..sound.len().min(RATE * 90)], among).map(|x| x.0).ok_or("no speech was heard in this file".into())
}

fn bare(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl Ears {
    pub fn open(file: &Path, vad: &Path, cores: usize) -> Result<Ears, String> {
        let mut models = Models::load_file(file, vad)?;
        models.set_threads(cores);
        Ok(Ears { models })
    }

    pub fn heard(&self, sound: &[f32], lang: &str, hint: Option<&str>) -> Result<Vec<Said>, String> {
        let mut s = Transcription::new(&self.models, lang, BEAM)?;
        if let Some(h) = hint {
            s.set_context(&[(h, 1.0)], TRUST);
        }
        s.push(sound);
        s.finish();
        let apart = ["zh", "yue", "ja", "th"].iter().any(|l| lang.starts_with(l));
        let mut out: Vec<Said> = vec![];
        for w in s.flatten() {
            let (a, b) = ((w.start as f64 - LATE).max(0.0), (w.end as f64 - LATE).max(0.0));
            let mark = bare(&w.text).is_empty();
            match out.last_mut() {
                Some(l) if w.join && (!apart || mark) => {
                    l.0 += &w.text;
                    l.2 = l.2.max(b);
                }
                _ if w.text.trim().is_empty() => {}
                _ => out.push((w.text.trim().to_string(), a, b)),
            }
        }
        Ok(out)
    }

    pub fn work(&self, sound: &[f32], lang: &str, job: &Value) -> Result<Value, String> {
        let length = sound.len() as f64 / RATE as f64;
        let text = job["text"].as_str().filter(|t| !t.trim().is_empty());
        let mut words = self.heard(sound, lang, text)?;
        if words.is_empty() {
            return Err("no speech was heard in this file".into());
        }
        if let Some(t) = text {
            words = spread(&t.split_whitespace().collect::<Vec<_>>(), &words, length);
        }
        let loud = Loud::of(sound);
        loud.settle(&mut words);
        let mut out = json!({"language": lang, "length": length});
        if job["check"] == true {
            let plain = self.heard(sound, lang, None)?;
            out["heard"] = json!(plain.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" "));
            let cuts = halts(&words, &loud);
            if let Some(f) = job["sound"].as_str().filter(|_| !cuts.is_empty()) {
                mended(Path::new(f), &cuts)?;
                let gone = |t: f64| cuts.iter().map(|(mid, less)| (t - (mid - less / 2.0)).clamp(0.0, *less)).sum::<f64>();
                words.iter_mut().for_each(|w| (w.1, w.2) = (w.1 - gone(w.1), w.2 - gone(w.2)));
                out["length"] = json!(length - cuts.iter().map(|c| c.1).sum::<f64>());
            }
        }
        let round = |t: f64| (t * 1000.0).round() / 1000.0;
        out["words"] = words.iter().map(|w| json!([w.0, round(w.1), round(w.1.max(w.2))])).collect();
        Ok(out)
    }
}

fn pairs(a: &[String], b: &[String]) -> Vec<(usize, usize)> {
    let wide = b.len() + 1;
    let mut best = vec![0u32; (a.len() + 1) * wide];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            best[i * wide + j] = if a[i] == b[j] && !a[i].is_empty() { best[(i + 1) * wide + j + 1] + 1 } else { best[(i + 1) * wide + j].max(best[i * wide + j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] && !a[i].is_empty() && best[i * wide + j] == best[(i + 1) * wide + j + 1] + 1 {
            out.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if best[(i + 1) * wide + j] >= best[i * wide + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

fn spread(script: &[&str], heard: &[Said], length: f64) -> Vec<Said> {
    let mut at: Vec<Option<(f64, f64)>> = vec![None; script.len()];
    let keys = |w: &mut dyn Iterator<Item = &str>| w.map(bare).collect::<Vec<_>>();
    for (i, j) in pairs(&keys(&mut script.iter().copied()), &keys(&mut heard.iter().map(|w| w.0.as_str()))) {
        at[i] = Some((heard[j].1, heard[j].2));
    }
    let mut out: Vec<Said> = vec![];
    let mut i = 0;
    while i < script.len() {
        if let Some((a, b)) = at[i] {
            out.push((script[i].to_string(), a, b));
            i += 1;
            continue;
        }
        let j = (i..script.len()).find(|j| at[*j].is_some()).unwrap_or(script.len());
        let from = out.last().map_or(heard.first().map_or(0.0, |w| w.1), |w| w.2);
        let to = at.get(j).copied().flatten().map_or(heard.last().map_or(length, |w| w.2), |x| x.0).max(from);
        let sizes: Vec<f64> = script[i..j].iter().map(|w| bare(w).chars().count().max(1) as f64).collect();
        let all: f64 = sizes.iter().sum();
        let mut done = 0.0;
        for (w, s) in script[i..j].iter().zip(sizes) {
            out.push((w.to_string(), from + (to - from) * done / all, from + (to - from) * (done + s) / all));
            done += s;
        }
        i = j;
    }
    out
}

pub struct Loud {
    power: Vec<f32>,
    top: f32,
}

impl Loud {
    pub fn of(sound: &[f32]) -> Loud {
        let power: Vec<f32> = sound.chunks_exact(RATE / 100).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
        let mut all = power.clone();
        all.sort_by(f32::total_cmp);
        let top = all.get(all.len() * 95 / 100).copied().unwrap_or(0.0);
        Loud { power, top }
    }

    fn at(&self, k: usize, share: f32) -> bool {
        self.power.get(k).is_some_and(|p| *p > self.top * share)
    }

    pub fn settle(&self, words: &mut [Said]) {
        let n = self.power.len();
        let slot = |t: f64| ((t * 100.0).round().max(0.0) as usize).min(n.saturating_sub(1));
        for i in 0..words.len() {
            let next = words.get(i + 1).map_or(n, |w| slot(w.1));
            let start = slot(words[i].1);
            let voiced = (start..next).find(|k| self.at(*k, 0.06)).unwrap_or(start);
            let from = (voiced + 5).max(slot(words[i].2 - 0.08));
            let hush = (from..next).find(|k| (*k..(*k + 6).min(next.max(*k + 1))).all(|q| !self.at(q, 0.04)) && next - k >= 6);
            words[i].2 = hush.map_or(if i + 1 < words.len() { words[i + 1].1 } else { n as f64 / 100.0 }, |k| k as f64 / 100.0).max(words[i].1);
        }
    }

    fn pauses(&self) -> Vec<(usize, usize)> {
        let (mut out, mut from) = (vec![], None);
        for k in 1..self.power.len() {
            match (self.at(k - 1, 0.04), self.at(k, 0.04)) {
                (true, false) => from = Some(k),
                (false, true) => out.extend(from.take().map(|a| (a, k)).filter(|(a, b)| b - a >= 12)),
                _ => {}
            }
        }
        out
    }
}

fn halts(words: &[Said], loud: &Loud) -> Vec<(f64, f64)> {
    if words.len() < 2 {
        return vec![];
    }
    let stops = |w: &str| w.trim_end_matches(['"', '\'', '»', '”', '’', ')', ']']).ends_with(['.', ',', ';', ':', '!', '?', '…', '–', '—']);
    let marks: Vec<bool> = (0..words.len()).map(|i| stops(&words[i].0) || bare(&words[(i + 1).min(words.len() - 1)].0).is_empty()).collect();
    let seats: Vec<(usize, usize, usize)> = loud.pauses().into_iter().map(|(a, b)| {
        let mid = (a + b) as f64 / 200.0;
        let off = |i: usize| (words[i].2 - mid).abs().min((words[i + 1].1 - mid).abs());
        ((0..words.len() - 1).min_by(|i, j| off(*i).total_cmp(&off(*j))).unwrap_or(0), a, b)
    }).collect();
    let taken = |k: usize| seats.iter().filter(|s| s.0 == k).count();
    let mut out = vec![];
    for &(i, a, b) in &seats {
        if marks[i] || words[i + 1].0.starts_with(['(', '[', '"', '«', '“', '„', '–', '—']) || b - a < 20 || taken(i) > 1 {
            continue;
        }
        if [i.checked_sub(1), Some(i + 1)].into_iter().flatten().any(|k| k < words.len() - 1 && marks[k] && taken(k) == 0) {
            continue;
        }
        let before = (0..i).rev().find(|k| marks[*k]).map_or(i + 1, |k| i - k);
        let after = (i + 1..words.len()).find(|k| marks[*k]).map_or(words.len() - 1 - i, |k| k - i);
        let want = if before.min(after) < 3 { 8 } else { 35 };
        if b - a > want + 2 {
            out.push(((a + b) as f64 / 200.0, (b - a - want) as f64 / 100.0));
        }
    }
    out
}

fn mended(file: &Path, cuts: &[(f64, f64)]) -> Result<(), String> {
    let raw = std::fs::read(file).map_err(|e| e.to_string())?;
    let word = |at: usize| raw.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (mut at, mut kind, mut data) = (12, None, None);
    while at + 8 <= raw.len() && data.is_none() {
        let long = word(at + 4);
        match &raw[at..at + 4] {
            b"fmt " => kind = Some((word(at + 12), raw.get(at + 20..at + 22).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize))),
            b"data" => data = Some((at + 8, long.min(raw.len() - at - 8))),
            _ => {}
        }
        at += 8 + long + long % 2;
    }
    let (Some((rate, size)), Some((from, long))) = (kind.filter(|k| k.0 > 0 && k.1 > 0), data) else { return Err("the voice file is no WAV file".into()) };
    let mut kept = vec![];
    let mut done = 0;
    for (mid, less) in cuts {
        let spot = |t: f64| ((t * rate as f64) as usize * size).min(long);
        let (a, b) = (spot(mid - less / 2.0), spot(mid + less / 2.0));
        kept.extend_from_slice(&raw[from + done.min(a)..from + a]);
        done = b;
    }
    kept.extend_from_slice(&raw[from + done..from + long]);
    let mut out = raw[..from].to_vec();
    out[from - 4..from].copy_from_slice(&(kept.len() as u32).to_le_bytes());
    out[4..8].copy_from_slice(&((from - 8 + kept.len()) as u32).to_le_bytes());
    out.extend(kept);
    std::fs::write(file, out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(all: &[(&str, f64, f64)]) -> Vec<Said> {
        all.iter().map(|w| (w.0.to_string(), w.1, w.2)).collect()
    }

    fn tone(spans: &[(f64, f64)], long: f64) -> Vec<f32> {
        (0..(long * RATE as f64) as usize).map(|i| i as f64 / RATE as f64).map(|t| if spans.iter().any(|s| t >= s.0 && t < s.1) { (0.4 * (1300.0 * t).sin()) as f32 } else { 0.0 }).collect()
    }

    fn wav(file: &Path, sound: &[f32]) {
        let mut out = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        out.extend((RATE as u32).to_le_bytes());
        out.extend((RATE as u32 * 2).to_le_bytes());
        out.extend(b"\x02\0\x10\0data");
        out.extend((sound.len() as u32 * 2).to_le_bytes());
        out.extend(sound.iter().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()));
        std::fs::write(file, out).unwrap();
    }

    #[test]
    fn a_halt_inside_a_phrase_is_shortened_and_a_pause_at_a_full_stop_stays() {
        let sound = tone(&[(0.1, 1.0), (1.5, 1.9), (2.5, 3.4)], 3.6);
        let words = said(&[("No", 0.1, 0.5), ("queue.", 0.5, 1.0), ("Ready", 1.5, 1.9), ("to", 2.5, 2.7), ("ride?", 2.7, 3.4)]);
        let cuts = halts(&words, &Loud::of(&sound));
        assert!(cuts.len() == 1 && (cuts[0].0 - 2.2).abs() < 0.02 && (cuts[0].1 - 0.52).abs() < 0.03, "{cuts:?}");
        let file = std::env::temp_dir().join(format!("postyframes-halt-{}.wav", std::process::id()));
        wav(&file, &sound);
        mended(&file, &cuts).unwrap();
        let raw = std::fs::read(&file).unwrap();
        let _ = std::fs::remove_file(&file);
        let left = (raw.len() - 44) as f64 / 2.0 / RATE as f64;
        assert!((left - (3.6 - cuts[0].1)).abs() < 0.001, "{left}");
        assert_eq!(u32::from_le_bytes([raw[40], raw[41], raw[42], raw[43]]) as usize, raw.len() - 44);
        assert_eq!(u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize, raw.len() - 8);
    }

    #[test]
    fn a_written_word_that_was_heard_otherwise_gets_the_time_between_its_neighbours() {
        let heard = said(&[("only", 0.2, 0.5), ("49", 0.6, 1.4), ("a", 1.5, 1.6), ("month", 1.6, 2.0)]);
        let all = spread(&["Only", "forty", "nine", "a", "month."], &heard, 2.2);
        assert_eq!(all.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["Only", "forty", "nine", "a", "month."]);
        assert!((all[0].1, all[1].1, all[2].2, all[4].2) == (0.2, 0.5, 1.5, 2.0) && all[1].2 == all[2].1 && all[1].2 > 0.9, "{all:?}");
        let none = spread(&["Quite", "different"], &heard, 2.2);
        assert!(none[0].1 == 0.2 && none[1].2 == 2.0, "{none:?}");
    }

    #[test]
    fn a_word_ends_where_it_falls_silent() {
        let mut words = said(&[("Fresh", 0.1, 0.4), ("bread.", 0.4, 0.8), ("Now", 1.5, 1.7)]);
        Loud::of(&tone(&[(0.1, 0.95), (1.5, 1.9)], 2.2)).settle(&mut words);
        assert!(words[0].2 == 0.4 && (words[1].2 - 0.95).abs() < 0.02 && (words[2].2 - 1.9).abs() < 0.02, "{words:?}");
        let mut early = said(&[("Bread.", 0.1, 0.8), ("The", 1.2, 1.3), ("rest", 1.72, 1.9)]);
        Loud::of(&tone(&[(0.1, 0.8), (1.35, 1.6), (1.72, 1.9)], 2.2)).settle(&mut early);
        assert!((early[1].2 - 1.6).abs() < 0.02, "a word that is timed too early keeps its sound: {early:?}");
    }

    #[test]
    fn every_language_has_one_part_and_every_voice_can_be_checked() {
        for l in ["en", "de", "fr", "es", "it", "pt", "hi", "nl", "ur", "zh", "ja", "pt-BR", "zh_CN"] {
            assert!(knows(l), "{l}");
        }
        assert!(!knows("xx") && !knows("e") && languages().len() > 60);
        assert_eq!((part("en").map(|p| p.name), part("fa").map(|p| p.name), part("bn").map(|p| p.name)), (Some("en-es-it-pt"), Some("fa"), Some("bn")));
        assert!(PARTS.iter().all(|p| p.sum.len() == 64 && p.size > 30_000_000));
    }
}
