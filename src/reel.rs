use crate::face::Face;
use crate::sound::plain;
use crate::trim::{again, fillers, Rest, Word};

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

const OPEN: [&str; 51] = [
    "the", "a", "an", "of", "to", "and", "because", "i", "we", "my", "our", "your", "their", "if", "der", "die", "das", "ein", "eine", "einen", "und", "weil", "ich", "wir", "mein", "el", "los", "las", "un", "una", "y", "porque", "yo", "mi", "le", "les", "une", "et", "je", "nous", "mon", "os", "uma", "e", "eu", "meu", "il", "gli", "io", "di", "del",
];

fn broken(words: &[Word]) -> bool {
    let long = words.iter().rposition(|w| !crate::trim::hum(&low(w))).map_or(0, |i| i + 1);
    let Some(last) = words[..long].last() else { return false };
    let cut = last.0.trim_end().ends_with(['-', '–', '—', '…']) || last.0.ends_with("...");
    let stop = |w: &Word| ends(&w.0) && !title_of(&w.0);
    !words[..long - 1].iter().any(stop) && (cut || !stop(last) && OPEN.contains(&low(last).as_str()) && !(last.0.ends_with(',') && low(last) == "to"))
}

pub fn slips(words: &[Word]) -> Vec<(f64, f64, String)> {
    let mut out: Vec<(f64, f64, String)> = again(words).into_iter().filter(|(i, j, n)| *n >= 3 && j - i <= n + 4 && broken(&words[*i..*j])).map(|(i, j, n)| (words[i].1, words[j - 1].2, format!("said again right after: \"{}\"", words[i..i + n].iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ")))).collect();
    for w in fillers(words, true).into_iter().map(|i| &words[i]) {
        if !out.iter().any(|o| w.1 >= o.0 && w.2 <= o.1) {
            out.push((w.1, w.2, format!("\"{}\"", w.0.trim_matches(|c: char| !c.is_alphanumeric()))));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

pub fn choices(words: &[Word], gone: &[(f64, f64)], turns: &[f64], speakers: &[(usize, usize)], long: f64, most: f64) -> Vec<Choice> {
    let all = lines(words);
    let left = |a: f64, b: f64| b - a - gone.iter().map(|g| (g.1.min(b) - g.0.max(a)).max(0.0)).sum::<f64>();
    let least = (most * 0.35).min(18.0);
    let wish = (most * 0.6).max(most.min(24.0) * 0.85);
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
            let score = open + inner * 0.8 + quick.min(3.2) + stop * 1.5 + rest + next - asks * 3.0 - cards.min(4.0) * 1.2 - (still - 1.5).max(0.0) - ((len - wish).abs() / most) * 1.5;
            let whose = |w: usize| speakers.iter().find(|s| s.0 <= w && w <= s.1);
            let barely = whose(last.j).is_some_and(|s| s.0 > first.i && words[last.j].2 - words[s.0].1 < 6.0 && s.1 > last.j);
            let begins_turn = whose(first.i).is_some_and(|s| s.0 == first.i);
            let ends_turn = whose(last.j).is_some_and(|s| s.1 == last.j);
            let score = score - f64::from(u8::from(barely)) * 5.0 + f64::from(u8::from(begins_turn)) * 0.8 + f64::from(u8::from(ends_turn)) * 0.8;
            out.push(Choice { from, to, first: first.i, last: last.j, score });
        }
    }
    let half = |c: &Choice| left(c.from, c.to) >= (most * 0.6).min(18.0);
    if out.iter().any(half) {
        out.retain(half);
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

pub fn telling(words: &[Word]) -> Vec<String> {
    let mut all: Vec<&[Word]> = lines(words).into_iter().filter(|l| ends(&words[l.j].0)).map(|l| &words[l.i..=l.j]).filter(|p| p.len() > 3).collect();
    all.sort_by(|a, b| opens(b).total_cmp(&opens(a)).then(a[0].1.total_cmp(&b[0].1)));
    all.into_iter().take(3).map(|p| p.iter().map(|w| w.0.trim()).collect::<Vec<_>>().join(" ")).collect()
}

pub fn title(words: &[Word], cut: &[(f64, f64, String)]) -> Option<String> {
    let start = words.first()?.1;
    let whole = lines(words).into_iter().filter(|l| ends(&words[l.j].0) && (l.i == 0 || ends(&words[l.i - 1].0))).map(|l| &words[l.i..=l.j]);
    let same = |p: &&[Word]| !cut.iter().any(|c| c.1 > p[0].1 && c.0 < p[p.len() - 1].2);
    let fits = |p: &&[Word]| (3..=8).contains(&p.len()) && p.iter().map(|w| w.0.chars().count() + 1).sum::<usize>() <= 44 && !LEAN.contains(&low(&p[0]).as_str());
    let score = |p: &[Word]| pull(p) + 1.5 + if p.len() > 3 { 0.2 } else { 0.0 } - if p[0].1 - start < 3.0 { 1.0 } else { 0.0 };
    let best = whole.filter(same).filter(fits).max_by(|a, b| score(a).total_cmp(&score(b)).then(b[0].1.total_cmp(&a[0].1)))?;
    let weak = ["you", "only", "most", "first", "primer", "primera", "primero", "erste", "première", "primeira", "como", "todos", "mai"];
    let plain: Vec<Word> = best.iter().filter(|w| !weak.contains(&low(w).as_str())).cloned().collect();
    if pull(&plain) <= 0.0 {
        return None;
    }
    let text = best.iter().map(|w| w.0.trim()).collect::<Vec<_>>().join(" ");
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

pub fn low_captions(faces: &[(Face, (f64, f64))], (fw, fh): (f64, f64), near: f64) -> Option<f64> {
    let chin = faces.iter().map(|(f, clip)| {
        let k = (fw / clip.0).max(fh / clip.1);
        ((f.y + f.h - 0.5) * clip.1 * k + fh / 2.0 + f.h * clip.1 * k * (near - 1.0) * 0.5) / fh
    }).fold(0.0, f64::max);
    (fh > fw * 1.2 && chin > 0.535).then(|| ((1.0 - chin - 0.015 - 0.122).max(0.17) * fh / 10.0).round() * 10.0)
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
        let c = &choices(&words, &[], &[], &[], long, 30.0)[0];
        assert!(words[c.first].0 == "Why" && ends(&words[c.last].0), "{} … {}", words[c.first].0, words[c.last].0);
        assert!(c.to - c.from <= 30.0 && c.to - c.from >= 10.0);
    }

    #[test]
    fn a_very_short_one_takes_the_next_sentences_too() {
        let words = said("Why do most people never finish a book? You only need 10 pages a day. The room was plain. There were some chairs. We sat there for a while. Then it rained for two days.");
        let long = words[words.len() - 1].2 + 1.0;
        for most in [8.0, 10.0] {
            let c = &choices(&words, &[], &[], &[], long, most)[0];
            assert!(c.to - c.from >= most * 0.6 && c.to - c.from <= most && ends(&words[c.last].0), "{most}: {} to {}", c.from, c.to);
        }
        let one = said("Why do most people never finish a book?");
        assert_eq!(choices(&one, &[], &[], &[], 20.0, 9.0).len(), 1);
    }

    #[test]
    fn a_short_stays_inside_one_picture() {
        let words = said("Why do most people never finish a book? You only need 10 pages a day. That is 12 books in one year. Nobody tells you that when you start.");
        let last = words[words.len() - 1].2;
        let c = &choices(&words, &[], &[0.05, last + 0.2], &[], last + 3.0, 30.0)[0];
        assert!(c.from > 0.05 && c.from < 0.18 && (c.to - last - 0.08).abs() < 0.01, "{} {}", c.from, c.to);
    }

    #[test]
    fn a_short_of_a_talk_does_not_end_on_the_first_words_of_an_answer() {
        let words = said("Why do most people never finish a book? You only need 10 pages a day. That is 12 books in one year. Nobody tells you that when you start. Thanks for that, Sarah. It is about time and it takes a while to say why that is so.");
        let turn = words.iter().position(|w| w.0 == "Thanks").unwrap();
        let last = words.len() - 1;
        let c = &choices(&words, &[], &[], &[(0, turn - 1), (turn, last)], words[last].2 + 2.0, words[turn + 4].2 + 0.6)[0];
        assert_eq!(c.last, turn - 1);
    }

    #[test]
    fn a_title_is_a_whole_sentence_of_the_clip() {
        let title = |text: &str| title(&said(text), &[]);
        assert_eq!(title("Welcome to the garden show of today. We talk about soil. Never water at noon. And then we go home, slowly and gladly.").as_deref(), Some("Never water at noon"));
        assert_eq!(title("And so on and so on"), None);
        assert_eq!(title("I have some questions for all of you now. The first one is for Kurt. We say it is a laboratory."), None);
        assert_eq!(title("People ask me about medicine a lot. It is simply wrong to say, vaccines are the biggest mistake ever. We measured it for years."), None);
        assert_eq!(title("I have seen many plans in my life. I do not think, you should always buy this fund. Good work takes time."), None);
        assert_eq!(title("I have seen many plans in my life. If someone always promises you more, you should run away from them as fast as you can."), None);
        let words = said("Dort hat er Brot verkauft und Kuchen. Er war immer der beste Bäcker. So war das.");
        assert!(super::title(&words, &[]).is_some());
        assert_eq!(super::title(&words, &[(words[7].1, words[7].2, String::new())]), None);
    }

    #[test]
    fn captions_go_under_a_chin_that_stands_low() {
        let face = |y| (Face { at: 0.0, x: 0.4, y, w: 0.2, h: 0.35, sure: 1.0 }, (1920.0, 1080.0));
        assert_eq!(low_captions(&[face(0.1)], (1080.0, 1920.0), 1.0), None);
        assert_eq!(low_captions(&[face(0.3)], (1920.0, 1080.0), 1.0), None);
        let b = low_captions(&[face(0.1), face(0.25)], (1080.0, 1920.0), 1.0).unwrap();
        assert!(1920.0 - b - 0.12 * 1920.0 > 0.6 * 1920.0 && b >= 320.0, "{b}");
    }

    #[test]
    fn only_a_sentence_that_breaks_off_is_a_slip() {
        let words = said("First we open the um First we open the box. Then we wait. Later first we open the window.");
        let s = slips(&words);
        assert!(s.len() == 1 && s[0].0 == 0.0 && s[0].1 < words[5].1, "{s:?}");
        assert_eq!(slips(&said("We need to um we need to open the box.")).len(), 1);
        for meant in ["I do not have to, I do not have to go.", "We have a plan now. We will not give up. We will not give up. We will not give up. That is my promise today.", "First you take the box. You open the box. You open the bag. Then you close it.", "You open the box, you open the bag, you open the door.", "Yes we can, yes we can, yes we can do it.", "I told you so, I told you so."] {
            assert!(slips(&said(meant)).is_empty(), "{meant}");
        }
    }

    #[test]
    fn a_word_of_the_language_is_no_filler() {
        for whole in ["Mein Vater war Bäcker. Er stand um vier Uhr auf. Dann fuhr er um fünf in die Stadt.", "Mi padre fue panadero. Con este horno hizo todo. Yo aprendí en este lugar.", "Meu pai era um padeiro. Tinha um forno pequeno. Um dia comprou um carro.", "Um dia.", "The ER is full and we wait for the doctor of the day.", "Was that good? Mhm. The pipe is 5 mm wide."] {
            assert!(slips(&said(whole)).is_empty(), "{whole}");
        }
        assert_eq!(slips(&said("So, um, the plan is that we, uh, go to the lake.")).len(), 2);
        assert_eq!(slips(&said("Wir gehen, ähm, um vier Uhr in die Stadt und er kommt mit.")).len(), 1);
    }
}
