use crate::{atword, cams, clip, face, film, hear, past, reel, sound, trim, watch, who};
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
        None => String::new(),
    };
    if !sound.is_empty() {
        said += &format!("Sound: the noise lies only {quiet:.0} dB under the voice, so{sound} takes it down and makes the words clearer. postyframes hear measures it\n");
    }
    said + &format!("Music, if the short needs some: postyframes music calm, then <audio src=\"…\" loop/> beside the scene: it goes down under the voice by itself. The film lasts {now:.1} s\n")
}

#[allow(clippy::too_many_arguments)]
fn cameras(set: &who::Seen, names: &[String], turns: &[who::Turn], shots: &[cams::Shown], words: &[trim::Word], kept: (f64, f64), mixed: bool, narrow: Option<usize>) -> String {
    let call = |k: usize| cams::name(&names[k]);
    let mut out = String::from("Cameras, lined up by what they all hear:\n");
    for (k, src) in names.iter().enumerate() {
        let what = if set.people.contains(&k) { "one person" } else if set.many[k] > 1 { "all of them" } else if set.face[k].is_some() { "farther away" } else { "no face found" };
        let late = set.late[k];
        let begun = if k == 0 { "its clock counts for keep, drop, show and words".to_string() } else if late.0 < 0.0 { format!("began {:.2} s later", -late.0) } else { format!("began {:.2} s earlier", late.0) };
        let drift = if (late.1 - late.0).abs() > 0.02 { format!(", its clock runs {:.0} ms away over the whole talk, which is evened out", (late.1 - late.0).abs() * 1000.0) } else { String::new() };
        out += &format!("  {src}: {what}, {begun}{drift}\n");
    }
    out += if mixed { "Each speaker has an own microphone: the film uses one sound made of them, in which the one who speaks is up and the others are down\n" } else { "All cameras hear the same sound, so the mouths and the voices tell who speaks. The sound of the first file is used\n" };
    let mine: Vec<&who::Turn> = turns.iter().filter(|t| t.to > kept.0 && t.from < kept.1).collect();
    out += &format!("Who speaks, {} turns, {:.0}% of the speech is clear in the picture or the sound:\n", mine.len(), set.told.sure * 100.0);
    for t in mine.iter().take(16) {
        out += &format!("  {:.1}s-{:.1}s {}: \"{}\"\n", t.from, t.to, call(t.who), some(&words[t.first..=t.last]));
    }
    if mine.len() > 16 {
        out += &format!("  and {} more\n", mine.len() - 16);
    }
    if let Some(k) = narrow.filter(|_| set.wide.is_none()) {
        out += &format!("{} is not used: in this shape its people do not fit beside each other\n", names[k]);
    }
    if set.told.sure < 0.7 {
        out += "THAT IS NOT CLEAR. Compare the turns with the words before you trust them\n";
    }
    out + &format!("{} cuts between the cameras in show=\"…\": to the speaker just before the first word, and in a long turn for a moment to {}. A turn under 1.3 s, like a yes, gets no cut. Change a time or a name there to cut otherwise\n", shots.len().saturating_sub(1), if set.wide.is_some() { "the camera that shows all, or to the listener" } else { "the listener" })
}

fn sideways(f: face::Face, (w, h): (f64, f64), (fw, fh): (u32, u32)) -> Option<f64> {
    let (stage, wide) = (fw as f64, w * (fh as f64 / h));
    (wide > stage * 1.02).then(|| (((stage / 2.0 - (f.x + f.w / 2.0) * wide) / (stage - wide)).clamp(0.0, 1.0) * 100.0).round())
}

pub fn start(files: &[PathBuf], out: Option<&str>, size: Option<(u32, u32)>, short: Option<f64>, wished: Option<String>) -> Result<String, String> {
    let file = files.first().ok_or("start needs a clip")?.as_path();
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
    let mut names = vec![name.clone()];
    for f in &files[1..] {
        if !f.is_file() {
            return Err(format!("can't read {}: there is no such file", f.display()));
        }
        let own = std::fs::canonicalize(f).ok().zip(whole(dir).ok()).and_then(|(f, d)| f.strip_prefix(d).ok().map(|p| p.to_string_lossy().replace('\\', "/")));
        names.push(own.ok_or(format!("a film only uses files in its own folder, and {} is not in the folder of {}. Put all cameras into one folder", f.display(), out.display()))?);
    }
    let track = out.with_file_name(format!("{}-sound.wav", out.file_stem().map_or("film".into(), |s| s.to_string_lossy().to_string())));
    let mut set = if files.len() > 1 {
        if track.exists() {
            return Err(format!("{} is already there. Give the film another name with -o, or remove it first", track.display()));
        }
        Some(who::look(files, &track)?)
    } else {
        None
    };
    let mixed = set.as_ref().and_then(|s| s.track.clone());
    let sounds = mixed.clone().unwrap_or(file.to_path_buf());
    let sounds_name = mixed.as_ref().map_or(name.clone(), |t| Path::new(&name).with_file_name(t.file_name().unwrap_or_default()).to_string_lossy().replace('\\', "/"));
    let known = known(&sounds, dir, &sounds_name)?;
    if let Some(m) = known.missing.as_ref().filter(|_| set.is_some()) {
        if let Some(t) = &mixed {
            let _ = std::fs::remove_file(t);
        }
        return Err(format!("the cuts from one speaker to the other are placed on what is said, and {m}. Nothing was written"));
    }
    if known.missing.is_none() && known.words.is_empty() {
        return Err(format!("nobody is heard speaking in {shown}, so no film was written. To show the clip in a film: <video src=\"{name}\" volume=\"1\"/>"));
    }
    let loud = trim::loud(&sounds, &known.words)?;
    let turns: Vec<f64> = watch::watch(file).map(|w| w.seen.into_iter().filter(|s| s.kind == watch::Kind::Big).map(|s| s.from).collect()).unwrap_or_default();
    if let Some(m) = known.missing.as_ref().filter(|_| short.is_some()) {
        return Err(format!("--short chooses by what is said, and {m}. Nothing was written"));
    }
    let mut rests = {
        let wave = wave(&sounds);
        trim::rests(&known.words, &loud, &turns, |a, b| tuned(&wave, a, b))
    };

    let pauses = rests.out.len();
    let mut slips = if short.is_some() { reel::slips(&known.words) } else { vec![] };
    let mut best = vec![];
    let speakers: Vec<(usize, usize)> = set.as_ref().map_or(vec![], |s| s.shots(&known.words, who::LONG).0.iter().map(|t| (t.first, t.last)).collect());
    if let Some(most) = short {
        rests.out.extend(slips.iter().map(|s| trim::Rest { from: s.0, to: s.1, before: String::new(), after: String::new() }));
        rests.out = joined(rests.out);
        let gone: Vec<(f64, f64)> = rests.out.iter().map(|r| (r.from, r.to)).collect();
        if long - gone.iter().map(|g| g.1 - g.0).sum::<f64>() > most {
            best = reel::choices(&known.words, &gone, &turns, &speakers, long, most);
            let first = best.first().ok_or(format!("no part of {shown} up to {most:.0} s begins and ends with a whole sentence. Give more seconds, like `--short {:.0}`, or choose by its words: postyframes hear {shown}, then keep=\"first words .. last words\"", (most * 1.6).min(180.0)))?;
            rests.out = reel::inside(first, rests.out);
            slips.retain(|s| s.1 > first.from && s.0 < first.to);
        }
    }
    let own = stage(w, h);
    let (fw, fh) = size.unwrap_or(own);
    let narrow = set.as_ref().and_then(|s| s.wide.filter(|k| s.face[*k].is_none_or(|f| f.w * s.shape[*k].0 * (fh as f64 / s.shape[*k].1).max(fw as f64 / s.shape[*k].0) > fw as f64 * 0.94)).filter(|k| s.shape[*k].0 / s.shape[*k].1 > fw as f64 / fh as f64 * 1.05));
    if let Some(s) = set.as_mut().filter(|s| narrow.is_some() && s.people.len() > 1) {
        s.wide = None;
    }
    let kept = best.first().map_or((0.0, long), |c| (c.from, c.to));
    let whole_words: Vec<trim::Word> = known.words.iter().filter(|w| w.2 > kept.0 && w.1 < kept.1).cloned().collect();
    let own_words: Vec<trim::Word> = known.words.iter().filter(|w| w.2 > kept.0 && w.1 < kept.1 && !slips.iter().any(|s| w.1 >= s.0 - 0.01 && w.2 <= s.1 + 0.01)).cloned().collect();

    let attr = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    let group = face::group(file, kept.0, kept.1);
    let (said_by, mut shots) = set.as_ref().map_or((vec![], vec![]), |s| s.shots(&known.words, if short.is_some() { 7.5 } else { who::LONG }));
    let begin = shots.iter().rposition(|s| s.at <= kept.0 + 0.3).unwrap_or(0);
    shots.drain(..begin);
    if let Some(s) = shots.first_mut() {
        s.at = (kept.0 * 100.0).floor() / 100.0;
    }
    shots.retain(|s| s.at < kept.1 - 0.4);
    let lead = shots.first().map_or(0, |s| s.cam);
    let seen = set.as_ref().map_or(group.map(|g| g.0), |s| s.face[lead]);
    let group = if set.is_some() { group.filter(|g| g.2 == 1) } else { group };
    let cropped = group.is_some_and(|g| g.2 > 1 && g.0.w * w * (fh as f64 / h) > fw as f64 * 0.85);
    let across = group.map(|g| if cropped { g.1 } else { g.0 }).and_then(|f| sideways(f, (w, h), (fw, fh)));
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
    let words = known.list.as_ref().map_or(String::new(), |l| format!(" words=\"{}\"", attr(l)));
    let keep = best.first().map_or(String::new(), |c| format!("\n    keep=\"exactly {:.2}s-{:.2}s\"", c.from, c.to));
    let drop = if rests.out.is_empty() && (known.words.is_empty() || !best.is_empty() || set.is_some()) { String::new() } else { format!("\n    drop=\"{}\"", listed(&rests.out)) };
    let used: Vec<(face::Face, (f64, f64))> = match &set {
        Some(s) => shots.iter().filter(|x| s.people.contains(&x.cam)).filter_map(|x| Some((s.face[x.cam]?, s.shape[x.cam]))).collect(),
        None => seen.filter(|_| !cropped).map(|f| (f, (w, h))).into_iter().collect(),
    };
    let lower = short.and_then(|_| reel::low_captions(&used, (fw as f64, fh as f64), if close.is_empty() { 1.0 } else { near }));
    let under = lower.map(|b| format!("\n  <captions look=\"karaoke\" style=\"bottom: {b:.0}px\"/>"));
    let captions = if let Some(c) = under.as_deref().filter(|_| !known.words.is_empty()) { c } else if known.words.is_empty() { "" } else if short.is_some() { "\n  <captions look=\"karaoke\"/>" } else { "\n  <captions/>" };
    let cut = |t: f64| t - kept.0 - rests.out.iter().map(|r| (r.to.min(t) - r.from.max(kept.0)).max(0.0)).sum::<f64>();
    let looks: Vec<face::Face> = match &set {
        None => face::faces(file, kept.0, kept.1).unwrap_or_default(),
        Some(s) => shots.iter().enumerate().flat_map(|(i, one)| {
            let (late, to) = (s.late[one.cam].0, shots.get(i + 1).map_or(kept.1, |n| n.at));
            let all = face::faces(&files[one.cam], 0.0, s.long[one.cam]).unwrap_or_default();
            let at = one.at;
            all.into_iter().map(move |f| face::Face { at: f.at - late, ..f }).filter(move |f| f.at >= at && f.at < to)
        }).collect(),
    };
    let angles = set.as_ref().map_or(String::new(), |s| {
        let time = |t: f64| format!("{t:.3}s");
        let used: Vec<usize> = (1..names.len()).filter(|k| narrow != Some(*k) || s.wide.is_some()).collect();
        let with: Vec<String> = used.iter().map(|k| {
            let late = if (s.late[*k].0 - s.late[*k].1).abs() < 0.001 { time(s.late[*k].0) } else { format!("{} to {}", time(s.late[*k].0), time(s.late[*k].1)) };
            let spot = s.face[*k].and_then(|f| sideways(f, s.shape[*k], (fw, fh))).map_or(String::new(), |x| format!(" {x}% 50%"));
            format!("{} {late}{spot}", attr(&names[*k]))
        }).collect();
        let short: Vec<String> = names.iter().map(|n| cams::name(n)).collect();
        let call = |k: usize| if short.iter().filter(|n| **n == short[k]).count() > 1 { names[k].clone() } else { short[k].clone() };
        let list: Vec<String> = shots.iter().map(|s| format!("{} {:.2}s", attr(&call(s.cam)), s.at)).collect();
        let list = list.chunks(6).map(|c| c.join(" | ")).collect::<Vec<_>>().join(" |\n      ");
        let sound = mixed.as_ref().map_or(String::new(), |_| format!("\n    track=\"{}\"", attr(&sounds_name)));
        format!("\n    with=\"{}\"\n    show=\"{list}\"{sound}", with.join(" | "))
    });
    let stage = atword::Stage { size: (fw as f64, fh as f64), clip: (w, h), across: across.unwrap_or(50.0) / 100.0, near: if close.is_empty() { 1.0 } else { near }, face: seen, faces: &looks };
    let pictures = atword::find(dir, &own_words, cut, long, &stage);
    let shown_too = &pictures.tags;
    let quiet = loud.under(f64::NEG_INFINITY);
    let sound = if short.is_some() && quiet < 32.0 { " clean=\"0.6\" eq=\"clear\"" } else { "" };
    let given = wished.is_some();
    let title = wished.or_else(|| short.and_then(|_| reel::title(&whole_words, &slips)));
    let (fw64, fh64) = (fw as f64, fh as f64);
    let spot_of = |t: &String| reel::place(t, seen, (fw64, fh64), (w, h), if close.is_empty() { 1.0 } else { near });
    let head = title.as_ref().map_or(String::new(), |t| {
        let reel::Place { top: high, letters, free } = spot_of(t);
        format!("\n  <div id=\"title\" until=\"3.4s\"{} style=\"position: absolute; left: 0px; top: {high:.0}px; width: {fw}px; display: flex; justify-content: center\">\n    <h1 style=\"margin: 0px; max-width: {:.0}px; padding: {:.0}px {:.0}px; border-radius: {:.0}px; background: #ffffff; color: #111111; font-size: {letters:.0}px; line-height: 1.1; font-weight: 800; letter-spacing: -0.02em; text-align: center\">{}</h1>\n  </div>", if free { "" } else { " over=\"face\"" }, fw64 * 0.84, letters * 0.22, letters * 0.4, letters * 0.28, attr(t))
    });
    let text = format!("<film width=\"{fw}\" height=\"{fh}\" fps=\"{fps}\">\n<scene id=\"talk\" duration=\"video\">\n  <video id=\"clip\" src=\"{}\"{words} volume=\"1\"{sound}{close}{angles}{keep}{drop}\n    style=\"position: absolute; left: 0px; top: 0px; width: {fw}px; height: {fh}px; object-fit: cover{spot}\"/>{shown_too}{captions}{head}\n</scene>\n</film>\n", attr(&name));
    film::room_for(&out)?;
    std::fs::write(&out, text).map_err(|e| format!("can't write {}: {e}", out.display()))?;
    past::start(&out, file);

    let gone: f64 = rests.out.iter().map(|r| r.to.min(kept.1) - r.from.max(kept.0)).sum::<f64>() + long - (kept.1 - kept.0);
    let mut said = format!("Wrote {}: {fw}×{fh}, {:.1} s of the {long:.1} s of {shown}. The clip itself is unchanged.\n", out.display(), long - gone);
    if let Some(set) = &set {
        said += &cameras(set, &names, &said_by, &shots, &known.words, kept, mixed.is_some(), narrow);
    }
    if short.is_some() {
        said += &told(&known.words, &best, &slips, title.as_deref().filter(|_| !given), sound, quiet, pauses, long - gone);
        if title.as_ref().is_some_and(|t| !spot_of(t).free) {
            said += "The title found no free room above or under the face and lies over its upper edge: a shorter one gets more room, or move it with top\n";
        }
        if title.is_none() {
            let told = reel::telling(&whole_words).iter().map(|s| format!("  \"{s}\"\n")).collect::<String>();
            said += &format!("No title: no short sentence of the clip says what it is about, and a short needs one in its first 3 s. Say in 3 to 7 words what the viewer gets, delete {} and run the same line again with `--title \"your words\"`: it is placed clear of the face where there is room. What the clip says most plainly:\n{told}", out.display());
        }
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
    if let Some(b) = lower {
        said += &format!("The captions stand lower than usual (bottom: {b:.0}px), under the chin, so that they leave the mouth free. The buttons of an app may lie there: say where the film goes, like <film for=\"tiktok\">, and check names what they cover\n");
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
