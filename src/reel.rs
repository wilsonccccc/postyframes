use crate::face::Face;
use crate::sound::plain;
use crate::trim::{again, Rest, Word, FILLERS};

pub const LONG: f64 = 58.0;

const LEAN: [&str; 74] = [
    "and", "but", "so", "because", "that", "this", "it", "its", "he", "she", "they", "which", "then", "also", "or", "yes", "no", "yeah", "well", "right", "okay", "ok", "those", "these", "there", "him", "her", "them", "too", "again", "like", "it's", "that's", "he's", "she's", "they're",
    "y", "pero", "eso", "esto", "ella", "ellos", "entonces", "porque", "sí", "bueno", "und", "aber", "das", "dies", "sie", "dann", "weil", "ja", "nein", "also", "et", "mais", "donc", "elle", "ils", "ça", "cela", "parce", "oui", "non", "mas", "isso", "ele", "ela", "então", "ma", "quindi", "perché",
];
const PULL: [&str; 71] = [
    "why", "how", "what", "never", "always", "most", "biggest", "best", "worst", "first", "secret", "mistake", "nobody", "everyone", "imagine", "you", "only", "truth", "wrong", "love", "hard", "hardest", "easy", "free", "dream", "change", "changed", "learn", "learned", "surprised", "problem", "remember", "believe",
    "nunca", "siempre", "sueño", "primer", "primera", "primero", "mejor", "peor", "cómo", "qué", "nadie", "todos", "imagina", "aprendí", "warum", "wie", "nie", "immer", "beste", "erste", "fehler", "niemand", "traum", "pourquoi", "comment", "jamais", "toujours", "meilleur", "première", "rêve", "personne", "como", "sempre", "melhor", "primeira", "sonho", "mai", "sogno",
];

pub struct Line {
    pub i: usize,
    pub j: usize,
}

pub struct Choice {
    pub from: f64,
    pub to: f64,
    pub first: usize,
    pub last: usize,
    pub score: f64,
}

fn low(w: &Word) -> String {
    plain(&w.0).concat().to_lowercase()
}

fn ends(w: &str) -> bool {
    w.trim_end_matches(['"', '”', '»', ')']).ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

fn title_of(w: &str) -> bool {
    ["mr.", "mrs.", "ms.", "dr.", "st.", "sr.", "sra."].contains(&w.to_lowercase().as_str())
}

pub fn lines(words: &[Word]) -> Vec<Line> {
    let mut out = vec![];
    let mut i = 0;
    for k in 0..words.len() {
        let last = k + 1 == words.len();
        if last || ends(&words[k].0) && !title_of(&words[k].0) || words[k + 1].1 - words[k].2 > 1.5 {
            out.push(Line { i, j: k });
            i = k + 1;
        }
    }
    out
}

fn pull(words: &[Word]) -> f64 {
    let n = words.iter().filter(|w| PULL.contains(&low(w).as_str())).count() as f64;
    let number = words.iter().any(|w| w.0.chars().any(|c| c.is_ascii_digit()));
    let asks = words.last().is_some_and(|w| w.0.contains('?'));
    n.min(3.0) * 0.8 + f64::from(u8::from(number)) * 1.2 + f64::from(u8::from(asks)) * 1.5
}

fn opens(words: &[Word]) -> f64 {
    let lean = words.first().is_some_and(|w| LEAN.contains(&low(w).as_str()));
    let small = words.len() < 4;
    let long = words.len() > 26;
    pull(words) * 1.4 - f64::from(u8::from(lean)) * 4.0 - f64::from(u8::from(small)) * 2.0 - f64::from(u8::from(long)) * 1.5
}

pub fn slips(words: &[Word]) -> Vec<(f64, f64, String)> {
    let mut out: Vec<(f64, f64, String)> = again(words).into_iter().filter(|(i, j, n)| *n >= 3 && j - i <= n + 4).map(|(i, j, n)| (words[i].1, words[j - 1].2, format!("said again right after: \"{}\"", words[i..i + n].iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ")))).collect();
    for w in words {
        if FILLERS.contains(&low(w).as_str()) && !out.iter().any(|o| w.1 >= o.0 && w.2 <= o.1) {
            out.push((w.1, w.2, format!("\"{}\"", w.0.trim_matches(|c: char| !c.is_alphanumeric()))));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

pub fn choices(words: &[Word], gone: &[(f64, f64)], turns: &[f64], long: f64, most: f64) -> Vec<Choice> {
    let all = lines(words);
    let left = |a: f64, b: f64| b - a - gone.iter().map(|g| (g.1.min(b) - g.0.max(a)).max(0.0)).sum::<f64>();
    let least = (most * 0.35).min(18.0);
    let mut out = vec![];
    for (a, first) in all.iter().enumerate() {
        let open = opens(&words[first.i..=first.j]);
        let from = if first.i == 0 { (words[0].1 - 0.25).max(0.0) } else { (words[first.i].1 - 0.25).max((words[first.i - 1].2 + words[first.i].1) / 2.0) };
        for last in &all[a..] {
            let to = words.get(last.j + 1).map_or((words[last.j].2 + 0.6).min(long), |n| (words[last.j].2 + 0.45).min((words[last.j].2 + n.1) / 2.0));
            let (begins, stops) = (words[first.i].1, words[last.j].2);
            let from = turns.iter().filter(|t| **t > from - 0.15 && **t < begins + 0.4).map(|t| (t + 0.12).min(((begins + words[first.i].2) / 2.0 - 0.02).max(t + 0.04))).fold(from, f64::max);
            let to = turns.iter().filter(|t| **t > stops - 0.1 && **t < to + 0.15).map(|t| t - 0.12).fold(to, f64::min);
            let cards = turns.iter().filter(|t| **t > from && **t < to).count() as f64;
            let len = left(from, to);
            if len > most {
                break;
            }
            if len < least {
                continue;
            }
            let said = &words[first.i..=last.j];
            let quick = said.len() as f64 / len;
            let rest = words.get(last.j + 1).map_or(1.0, |n| (n.1 - words[last.j].2).min(1.0));
            let stop = f64::from(u8::from(ends(&words[last.j].0)));
            let asks = f64::from(u8::from(words[last.j].0.contains('?')));
            let next = all.iter().find(|l| l.i == last.j + 1).map_or(0.0, |l| if LEAN.contains(&low(&words[l.i]).as_str()) { -1.2 } else { 0.4 });
            let inner = all.iter().filter(|l| l.i >= first.i && l.j <= last.j).map(|l| pull(&words[l.i..=l.j])).sum::<f64>() / (len / 10.0).max(1.0);
            let still = said.windows(2).map(|w| left(w[0].2, w[1].1.max(w[0].2)).max(0.0)).fold(0.0, f64::max);
            let score = open + inner * 0.8 + quick.min(3.2) + stop * 1.5 + rest + next - asks * 3.0 - cards.min(4.0) * 1.2 - (still - 1.5).max(0.0) - ((len - most * 0.6).abs() / most) * 1.5;
            out.push(Choice { from, to, first: first.i, last: last.j, score });
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut best: Vec<Choice> = vec![];
    for c in out {
        if best.len() < 3 && best.iter().all(|b| c.from >= b.to || c.to <= b.from) {
            best.push(c);
        }
    }
    best
}

pub fn title(words: &[Word]) -> Option<String> {
    let start = words.first()?.1;
    let stop = |k: usize| crate::lang::stops(&words[k].0) && !title_of(&words[k].0) || k + 1 == words.len();
    let opens = |k: usize| k == 0 || ends(&words[k - 1].0) && !title_of(&words[k - 1].0);
    let mut parts: Vec<(&[Word], bool)> = vec![];
    for i in (0..words.len()).filter(|i| *i == 0 || stop(i - 1)) {
        for k in (i..words.len().min(i + 8)).filter(|k| stop(*k)) {
            parts.push((&words[i..=k], opens(i)));
            if ends(&words[k].0) {
                break;
            }
        }
    }
    let fits = |(p, _): &&(&[Word], bool)| (3..=8).contains(&p.len()) && p.iter().map(|w| w.0.chars().count() + 1).sum::<usize>() <= 44 && !LEAN.contains(&low(&p[0]).as_str()) && !p.iter().any(|w| FILLERS.contains(&low(w).as_str()));
    let bare = |p: &[Word]| ["the", "a", "an", "my", "your", "our", "his", "their", "el", "la", "los", "las", "un", "una", "mi", "der", "die", "ein", "eine", "le", "les", "une", "o", "os", "as", "um", "uma", "il", "lo"].contains(&low(&p[0]).as_str());
    let score = |(p, first): &(&[Word], bool)| pull(p) - if bare(p) && !ends(&p[p.len() - 1].0) { 2.0 } else { 0.0 } + if ends(&p[p.len() - 1].0) { 0.6 } else { 0.0 } + if *first { 0.9 } else { 0.0 } + if p.len() > 3 { 0.2 } else { 0.0 } - if p[0].1 - start < 3.0 { 1.0 } else { 0.0 };
    let best = parts.iter().filter(fits).max_by(|a, b| score(a).total_cmp(&score(b)).then(b.0[0].1.total_cmp(&a.0[0].1)))?;
    if score(best) < 1.0 {
        return None;
    }
    let text = best.0.iter().map(|w| w.0.trim()).collect::<Vec<_>>().join(" ");
    let text = text.trim_end_matches(['.', ',', ';', ':']).to_string();
    let mut c = text.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn wrapped(text: &str, letters: f64, room: f64) -> f64 {
    let (mut rows, mut at) = (1.0, 0.0);
    for w in text.split_whitespace() {
        let wide = w.chars().count() as f64 * letters * 0.58;
        if at > 0.0 && at + wide + letters * 0.26 > room {
            (rows, at) = (rows + 1.0, 0.0);
        }
        at += wide + if at > 0.0 { letters * 0.26 } else { 0.0 };
    }
    rows
}

pub struct Place {
    pub top: f64,
    pub letters: f64,
    pub free: bool,
}

pub fn place(text: &str, face: Option<Face>, (fw, fh): (f64, f64), clip: (f64, f64), near: f64) -> Place {
    let tall = fh > fw * 1.2;
    let (top, end) = if tall { (fh * 0.15, fh * 0.52) } else { (fh * 0.06, fh * 0.7) };
    let k = (fw / clip.0).max(fh / clip.1);
    let y = |v: f64| (v - 0.5) * clip.1 * k + fh / 2.0;
    let (over, under) = face.map_or((end, end), |f| {
        let high = f.h * clip.1 * k;
        (y(f.y) - high * (0.12 + (near - 1.0) * 0.5), y(f.y + f.h) + high * (0.06 + (near - 1.0) * 0.5))
    });
    let long = text.split_whitespace().map(|w| w.chars().count()).max().unwrap_or(1) as f64;
    let side = fw.min(fh);
    let most = (fw * 0.76 / (long * 0.58)).min(side * 0.125);
    for step in 0..12 {
        let letters = (most * (1.0 - step as f64 * 0.05)).floor();
        if letters < side * 0.055 {
            break;
        }
        let high = wrapped(text, letters, fw * 0.84 - letters * 0.8) * letters * 1.1 + letters * 0.44;
        if top + high <= over {
            return Place { top, letters, free: true };
        }
        if under + high <= end {
            return Place { top: under, letters, free: true };
        }
    }
    Place { top, letters: most.min(side * 0.075).floor(), free: false }
}

pub fn inside(kept: &Choice, rests: Vec<Rest>) -> Vec<Rest> {
    rests.into_iter().filter(|r| r.to > kept.from && r.from < kept.to).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Vec<Word> {
        let mut t = 0.0;
        text.split_whitespace().map(|w| {
            let a = t;
            t += if ends(w) { 0.7 } else { 0.35 };
            (w.to_string(), a, a + 0.3)
        }).collect()
    }

    #[test]
    fn a_short_begins_with_a_thought_of_its_own_and_ends_with_one() {
        let filler = "The room was painted in a plain colour and there were some chairs. ".repeat(9);
        let good = "Why do most people never finish a book? You only need 10 pages a day. That is 12 books in one year. Nobody tells you that when you start. I learned it from my first teacher in a small school. She gave me one page and one pencil and she waited. ";
        let words = said(&format!("{filler}And it was like this for him. {good}{filler}"));
        let long = words[words.len() - 1].2 + 1.0;
        let c = &choices(&words, &[], &[], long, 30.0)[0];
        assert!(words[c.first].0 == "Why" && ends(&words[c.last].0), "{} … {}", words[c.first].0, words[c.last].0);
        assert!(c.to - c.from <= 30.0 && c.to - c.from >= 10.0);
    }

    #[test]
    fn a_short_stays_inside_one_picture() {
        let words = said("Why do most people never finish a book? You only need 10 pages a day. That is 12 books in one year. Nobody tells you that when you start.");
        let last = words[words.len() - 1].2;
        let c = &choices(&words, &[], &[0.05, last + 0.2], last + 3.0, 30.0)[0];
        assert!(c.from > 0.05 && c.from < 0.18 && (c.to - last - 0.08).abs() < 0.01, "{} {}", c.from, c.to);
    }

    #[test]
    fn a_title_is_said_in_the_clip_word_for_word() {
        let words = said("Welcome to the garden show of today. We talk about soil. Never water at noon. And then we go home, slowly and gladly.");
        assert_eq!(title(&words).as_deref(), Some("Never water at noon"));
        assert_eq!(title(&said("And so on and so on")), None);
    }

    #[test]
    fn only_a_repeat_right_after_is_a_slip() {
        let words = said("First we open the um First we open the box. Then we wait. Later first we open the window.");
        let s = slips(&words);
        assert!(s.len() == 1 && s[0].0 == 0.0 && s[0].1 < words[5].1, "{s:?}");
    }
}
