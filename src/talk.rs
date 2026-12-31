use crate::{atword, clip, face, film, hear, past, reel, sound, trim, watch};
use std::path::{Path, PathBuf};

pub fn is(file: &str) -> bool {
    let low = file.to_ascii_lowercase();
    ["mp4", "mov", "webm", "mkv", "m4v", "mp3", "wav", "m4a", "aac", "flac", "ogg"].iter().any(|e| low.ends_with(&format!(".{e}")))
}

fn stage(w: f64, h: f64) -> (u32, u32) {
    let k = (1920.0 / w.max(h)).min(1080.0 / w.min(h));
    let even = |v: f64| ((v * k / 2.0).round() as u32 * 2).max(2);
    let own = (even(w), even(h));
    [(1080u32, 1920u32), (1920, 1080), (1080, 1080)].into_iter().find(|s| s.0.abs_diff(own.0) <= 10 && s.1.abs_diff(own.1) <= 10).unwrap_or(own)
}

fn listed(rests: &[trim::Rest]) -> String {
    let all: Vec<String> = rests.iter().map(|r| format!("{:.2}s-{:.2}s", r.from, r.to)).collect();
    all.chunks(5).map(|c| c.join(" | ")).collect::<Vec<_>>().join(" |\n      ")
}

const RATE: usize = 8000;

fn wave(file: &Path) -> Vec<f32> {
    let made = std::process::Command::new("ffmpeg").args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", sound::MEDIA, "-i"]).arg(file).args(["-map", "0:a:0", "-af", &format!("highpass=f=90,lowpass=f=1500,aresample={RATE}:async=1:first_pts=0"), "-ac", "1", "-f", "f32le", "-"]).output();
    made.map_or(vec![], |o| o.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

fn tuned(wave: &[f32], from: f64, to: f64) -> bool {
    let at = |t: f64| ((t * RATE as f64) as usize).min(wave.len());
    let alike = |part: &[f32], lag: usize| {
        let (a, b) = (&part[lag..], &part[..part.len() - lag]);
        let power = |x: &[f32]| x.iter().map(|v| (v * v) as f64).sum::<f64>();
        a.iter().zip(b).map(|(x, y)| (x * y) as f64).sum::<f64>() / (power(a) * power(b)).sqrt().max(1e-12)
    };
    let (mut sung, mut all) = (0, 0);
    for part in wave[at(from)..at(to)].as_chunks::<1200>().0 {
        let first = (8..400).find(|lag| alike(part, *lag) < 0.3).unwrap_or(400);
        let best = (first..400).map(|lag| alike(part, lag)).fold(0.0, f64::max);
        let mains = alike(part, RATE / 50).max(alike(part, RATE / 60));
        all += 1;
        sung += usize::from(best > 0.6 && mains < 0.9 * best);
    }
    all > 0 && sung * 2 > all
}

struct Known {
    words: Vec<trim::Word>,
    list: Option<String>,
    missing: Option<String>,
}

fn known(file: &Path, dir: &Path, name: &str) -> Result<Known, String> {
    let list = file.with_extension("json");
    if list.exists() {
        let words = sound::list(&list).map_err(|m| format!("{} lies beside the clip but holds no list of its words: {m}. Write it again with: postyframes hear {} -o {}", list.display(), file.display(), list.display()))?;
        return Ok(Known { words, list: Path::new(name).with_extension("json").to_str().map(str::to_string), missing: None });
    }
    let cache = dir.join(".postyframes");
    if let Some(m) = sound::unheard(dir, &cache, name) {
        return Ok(Known { words: vec![], list: None, missing: Some(m) });
    }
    Ok(Known { words: sound::heard(dir, &cache, name)?.words, list: None, missing: None })
}

fn joined(mut all: Vec<trim::Rest>) -> Vec<trim::Rest> {
    all.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut out: Vec<trim::Rest> = vec![];
    for r in all {
        match out.last_mut().filter(|p| r.from - p.to < 0.12) {
            Some(p) => p.to = p.to.max(r.to),
            None => out.push(r),
        }
    }
    out
}

fn some(words: &[trim::Word]) -> String {
    let all = |w: &[trim::Word]| w.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ");
    if words.len() <= 14 { all(words) } else { format!("{} … {}", all(&words[..7]), all(&words[words.len() - 7..])) }
}

#[allow(clippy::too_many_arguments)]
fn told(words: &[trim::Word], best: &[reel::Choice], slips: &[(f64, f64, String)], title: Option<&str>, sound: &str, quiet: f64, pauses: usize, now: f64) -> String {
    let mut said = String::new();
    if let Some((first, others)) = best.split_first() {
        said += &format!("Chosen: {:.1}s to {:.1}s, \"{}\". Judged by its words alone: it begins with a thought of its own, ends with a whole sentence and has little rest. Read it: postyframes hear on the clip\n", first.from, first.to, some(&words[first.first..=first.last]));
        for o in others {
            said += &format!("  or {:.1}s to {:.1}s, \"{}\": keep=\"exactly {:.2}s-{:.2}s\" and no drop\n", o.from, o.to, some(&words[o.first..=o.last]), o.from, o.to);
        }
    }
    said += &format!("Taken out in the whole clip: {pauses} pause{}. In this part {} slip{}{}\n", if pauses == 1 { "" } else { "s" }, slips.len(), if slips.len() == 1 { "" } else { "s" }, if slips.is_empty() { String::new() } else { format!(": {}", slips.iter().take(12).map(|s| format!("{} at {:.2}s", s.2, s.0)).collect::<Vec<_>>().join(", ")) });
    said += &match title {
        Some(t) => format!("Title for the first 3.4 s, said in the clip word for word: \"{t}\". Write a better one if you know what the viewer gets\n"),
        None => "No title: no short sentence of the clip says what it is about. Write 3 to 7 words over the first 3 s: <h1 until=\"3.4s\">\n".to_string(),
    };
    if !sound.is_empty() {
        said += &format!("Sound: the noise lies only {quiet:.0} dB under the voice, so{sound} takes it down and makes the words clearer. postyframes hear measures it\n");
    }
    said + &format!("Music, if the short needs some: postyframes music calm, then <audio src=\"…\" loop/> beside the scene: it goes down under the voice by itself. The film lasts {now:.1} s\n")
}

pub fn start(file: &Path, out: Option<&str>, size: Option<(u32, u32)>, short: Option<f64>) -> Result<String, String> {
    let size = size.or(short.map(|_| (1080, 1920)));
    let shown = file.display();
    if !file.is_file() {
        return Err(format!("can't read {shown}: there is no such file"));
    }
    let long = sound::length(file)?;
    let (w, h) = clip::shape(file).ok_or(format!("{shown} has no picture. start makes a film of a clip in which someone is seen speaking. For a sound file write a film with <voice src=\"…\">: postyframes guide sound"))?;
    if hear::silent(file) {
        return Err(format!("{shown} has no sound track, so there are no pauses and no words to go by. To show it in a film: <video src=\"…\"/>, postyframes guide sound"));
    }
    let beside = file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let out = out.map_or_else(|| file.with_file_name("film.html"), PathBuf::from);
    if out.exists() {
        return Err(format!("{} is already there. Give another name with -o, or remove it first", out.display()));
    }
    let dir = out.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let whole = |p: &Path| std::fs::canonicalize(p).map_err(|e| format!("can't read {}: {e}", p.display()));
    let name = dir.is_dir().then(|| whole(dir)).transpose()?.and_then(|d| whole(file).ok()?.strip_prefix(d).ok().map(|p| p.to_string_lossy().replace('\\', "/")));
    let name = name.ok_or(format!("a film only uses files in its own folder, and {shown} is not in the folder of {}. Write it beside the clip: -o {}", out.display(), beside.join("film.html").display()))?;
    let known = known(file, dir, &name)?;
    if known.missing.is_none() && known.words.is_empty() {
        return Err(format!("nobody is heard speaking in {shown}, so no film was written. To show the clip in a film: <video src=\"{name}\" volume=\"1\"/>"));
    }
    let loud = trim::loud(file, &known.words)?;
    let turns: Vec<f64> = watch::watch(file).map(|w| w.seen.into_iter().filter(|s| s.kind == watch::Kind::Big).map(|s| s.from).collect()).unwrap_or_default();
    if let Some(m) = known.missing.as_ref().filter(|_| short.is_some()) {
        return Err(format!("--short chooses by what is said, and {m}. Nothing was written"));
    }
    let mut rests = {
        let wave = wave(file);
        trim::rests(&known.words, &loud, &turns, |a, b| tuned(&wave, a, b))
    };

    let pauses = rests.out.len();
    let mut slips = if short.is_some() { reel::slips(&known.words) } else { vec![] };
    let mut best = vec![];
    if let Some(most) = short {
        rests.out.extend(slips.iter().map(|s| trim::Rest { from: s.0, to: s.1, before: String::new(), after: String::new() }));
        rests.out = joined(rests.out);
        let gone: Vec<(f64, f64)> = rests.out.iter().map(|r| (r.from, r.to)).collect();
        if long - gone.iter().map(|g| g.1 - g.0).sum::<f64>() > most {
            best = reel::choices(&known.words, &gone, &turns, long, most);
            let first = best.first().ok_or(format!("no part of {shown} up to {most:.0} s begins and ends with a whole sentence. Give more seconds, like --short {:.0}, or choose by its words: postyframes hear {shown}, then keep=\"first words .. last words\"", (most * 1.6).min(180.0)))?;
            rests.out = reel::inside(first, rests.out);
            slips.retain(|s| s.1 > first.from && s.0 < first.to);
        }
    }
    let kept = best.first().map_or((0.0, long), |c| (c.from, c.to));
    let whole_words: Vec<trim::Word> = known.words.iter().filter(|w| w.2 > kept.0 && w.1 < kept.1).cloned().collect();
    let own_words: Vec<trim::Word> = known.words.iter().filter(|w| w.2 > kept.0 && w.1 < kept.1 && !slips.iter().any(|s| w.1 >= s.0 - 0.01 && w.2 <= s.1 + 0.01)).cloned().collect();

    let own = stage(w, h);
    let (fw, fh) = size.unwrap_or(own);
    let group = face::group(file, kept.0, kept.1);
    let seen = group.map(|g| g.0);
    let cropped = group.is_some_and(|g| g.2 > 1 && g.0.w * w * (fh as f64 / h) > fw as f64 * 0.85);
    let across = group.map(|g| if cropped { g.1 } else { g.0 }).and_then(|f| {
        let (stage, wide) = (fw as f64, w * (fh as f64 / h));
        (wide > stage * 1.02).then(|| (((stage / 2.0 - (f.x + f.w / 2.0) * wide) / (stage - wide)).clamp(0.0, 1.0) * 100.0).round())
    });
    let spot = across.map_or(String::new(), |x| format!("; object-position: {x}% 50%"));
    let inner = rests.out.iter().any(|r| r.from > kept.0 && r.to < kept.1);
    let large = (fw as f64 / w).max(fh as f64 / h);
    let near = seen.filter(|_| !cropped).map_or(0.0, |f| {
        let room = if fh as f64 > fw as f64 * 1.2 { 0.37 } else { 0.45 };
        let fits = (room * fh as f64 / (f.h * h * large)).min(0.5 * fw as f64 / (f.w * w * large));
        (fits.min(2.0 / large).min(1.3) * 100.0).floor() / 100.0
    });
    let close = if near >= 1.12 && inner { format!(" punch=\"{near} face\"") } else { String::new() };
    let fps = clip::rate(file).map_or(30, |r| r.round().clamp(24.0, 60.0) as u32);
    let attr = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    let words = known.list.as_ref().map_or(String::new(), |l| format!(" words=\"{}\"", attr(l)));
    let keep = best.first().map_or(String::new(), |c| format!("\n    keep=\"exactly {:.2}s-{:.2}s\"", c.from, c.to));
    let drop = if rests.out.is_empty() && (known.words.is_empty() || !best.is_empty()) { String::new() } else { format!("\n    drop=\"{}\"", listed(&rests.out)) };
    let captions = if known.words.is_empty() { "" } else if short.is_some() { "\n  <captions look=\"karaoke\"/>" } else { "\n  <captions/>" };
    let cut = |t: f64| t - kept.0 - rests.out.iter().map(|r| (r.to.min(t) - r.from.max(kept.0)).max(0.0)).sum::<f64>();
    let looks = face::faces(file, kept.0, kept.1).unwrap_or_default();
    let stage = atword::Stage { size: (fw as f64, fh as f64), clip: (w, h), across: across.unwrap_or(50.0) / 100.0, near: if close.is_empty() { 1.0 } else { near }, face: seen, faces: &looks };
    let pictures = atword::find(dir, &own_words, cut, long, &stage);
    let shown_too = &pictures.tags;
    let quiet = loud.under(f64::NEG_INFINITY);
    let sound = if short.is_some() && quiet < 32.0 { " clean=\"0.6\" eq=\"clear\"" } else { "" };
    let title = short.and_then(|_| reel::title(&whole_words, &slips));
    let (fw64, fh64) = (fw as f64, fh as f64);
    let spot_of = |t: &String| reel::place(t, seen, (fw64, fh64), (w, h), if close.is_empty() { 1.0 } else { near });
    let head = title.as_ref().map_or(String::new(), |t| {
        let reel::Place { top: high, letters, free } = spot_of(t);
        format!("\n  <div id=\"title\" until=\"3.4s\"{} style=\"position: absolute; left: 0px; top: {high:.0}px; width: {fw}px; display: flex; justify-content: center\">\n    <h1 style=\"margin: 0px; max-width: {:.0}px; padding: {:.0}px {:.0}px; border-radius: {:.0}px; background: #ffffff; color: #111111; font-size: {letters:.0}px; line-height: 1.1; font-weight: 800; letter-spacing: -0.02em; text-align: center\">{}</h1>\n  </div>", if free { "" } else { " over=\"face\"" }, fw64 * 0.84, letters * 0.22, letters * 0.4, letters * 0.28, attr(t))
    });
    let text = format!("<film width=\"{fw}\" height=\"{fh}\" fps=\"{fps}\">\n<scene id=\"talk\" duration=\"video\">\n  <video id=\"clip\" src=\"{}\"{words} volume=\"1\"{sound}{close}{keep}{drop}\n    style=\"position: absolute; left: 0px; top: 0px; width: {fw}px; height: {fh}px; object-fit: cover{spot}\"/>{shown_too}{captions}{head}\n</scene>\n</film>\n", attr(&name));
    film::room_for(&out)?;
    std::fs::write(&out, text).map_err(|e| format!("can't write {}: {e}", out.display()))?;
    past::start(&out, file);

    let gone: f64 = rests.out.iter().map(|r| r.to.min(kept.1) - r.from.max(kept.0)).sum::<f64>() + long - (kept.1 - kept.0);
    let mut said = format!("Wrote {}: {fw}×{fh}, {:.1} s of the {long:.1} s of {shown}. The clip itself is unchanged.\n", out.display(), long - gone);
    if short.is_some() {
        said += &told(&known.words, &best, &slips, title.as_deref(), sound, quiet, pauses, long - gone);
    } else if !rests.out.is_empty() {
        said += &format!("Taken out: {} pause{}, {gone:.1} s. To put one back, delete it from drop=\"…\" in the film:\n", rests.out.len(), if rests.out.len() == 1 { "" } else { "s" });
        for r in &rests.out {
            let place = match (r.before.is_empty(), r.after.is_empty()) {
                (true, true) => String::new(),
                (true, false) => format!("  before \"{}\"", r.after),
                (false, true) => format!("  after \"{}\"", r.before),
                (false, false) => format!("  between \"{}\" and \"{}\"", r.before, r.after),
            };
            said += &format!("  {:.2}s-{:.2}s  {:.1} s{place}\n", r.from, r.to, r.to - r.from);
        }
        said += &format!("At each cut at least {:.1} s of rest stays, half after the last sound and half before the next, so that a word can fade and the speaker can breathe; a breath before a word stays whole. Pauses under {} s were left alone\n", trim::REST * 2.0, trim::LONG);
    }
    for (a, b, why) in rests.left.iter().filter(|r| r.1 > kept.0 && r.0 < kept.1) {
        said += &format!("Left in: the pause {a:.2}s-{b:.2}s, because {why}\n");
    }
    if let Some(why) = &rests.why {
        said += &format!("No pause was taken out: {why}\n");
    }
    said += "Only the sound was judged, and changes of the whole picture. What someone does or shows without a word was not looked at: postyframes facts lists each cut, postyframes sheet shows it\n";
    match &known.missing {
        Some(m) => said += &format!("No captions, because {m}. Then write <captions/> under the <video>. Whether someone speaks was not judged either\n"),
        None => {
            let hints = trim::hints(if short.is_some() { &own_words } else { &known.words }, Some(&loud));
            if !hints.is_empty() {
                said += &format!("Not cut, only suggested. Add what is in drop=\"…\" to the drop of the film, with | between:\n{hints}");
            }
        }
    }
    if known.missing.is_none() {
        said += &pictures.said;
    }
    said += &match (seen.is_some(), close.is_empty()) {
        (true, false) => format!("Close-ups:{close} comes closer to the face at a cut and goes back at a later one, at least 4 s apart. Without it the picture stays as it is\n"),
        (true, true) if cropped => "No close-ups: several people, and not all of them fit into this shape\n".to_string(),
        (true, true) if inner && large * 1.12 > 2.0 => format!("No close-ups: the clip is already drawn {large:.1} times its own size, so closer it would look soft\n"),
        (true, true) if inner => "No close-ups: the face is already large, closer it would touch the edge or the captions\n".to_string(),
        (true, true) => String::new(),
        _ => "No close-ups: no face was found, which is no proof that there is none. punch=\"1.3 40% 30%\" comes closer to a place in the picture at the cuts\n".to_string(),
    };
    let (clip, stage) = (w / h, fw as f64 / fh as f64);
    if size.is_some() && (clip / stage - 1.0).abs() > 0.02 {
        said += &if let Some(x) = across { format!("The clip is cropped to fit {fw}×{fh}, around the face: object-position: {x}% 50%, one place for the whole clip. {}Look at it with postyframes sheet {}\n", if cropped { format!("{} FACES WERE FOUND AND ONLY ONE FITS: whoever stands beside it is not seen, also when they speak. Without --size all stay in the picture. ", group.map_or(0, |g| g.2)) } else { String::new() }, out.display()) } else { format!("The clip is cropped around its middle to fit {fw}×{fh}. No face was found to go by: look at it with postyframes sheet {}\n", out.display()) };
    } else if size.is_none() && clip > 0.8 {
        said += "For a phone: --size 1080x1920. The clip is then cropped around the face, or its middle if none is found, so look whether the speaker is still in the picture\n";
    }
    let o = out.display();
    said += &format!("Next: postyframes check {o}, look at it with postyframes sheet {o}, then postyframes render {o} -o film.mp4\n");
    Ok(said)
}
