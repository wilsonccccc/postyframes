pub struct Look {
    pub name: &'static str,
    tall: usize,
    wide: usize,
    size: f64,
    weight: f32,
    upper: bool,
}

const fn look(name: &'static str, tall: usize, wide: usize, size: f64, weight: f32, upper: bool) -> Look {
    Look { name, tall, wide, size, weight, upper }
}

pub const LOOKS: [Look; 16] = [
    look("box", 24, 42, 7.0, 800.0, false),
    look("plain", 24, 42, 7.0, 800.0, false),
    look("karaoke", 24, 42, 7.0, 800.0, false),
    look("word", 1, 1, 13.0, 800.0, false),
    look("outline", 22, 38, 7.5, 800.0, false),
    look("pill", 22, 38, 7.4, 800.0, false),
    look("pop", 16, 28, 9.5, 900.0, true),
    look("build", 26, 42, 7.0, 800.0, false),
    look("card", 28, 42, 5.6, 700.0, false),
    look("punch", 20, 32, 12.0, 900.0, true),
    look("quiet", 48, 64, 4.6, 500.0, false),
    look("marker", 24, 40, 6.6, 800.0, false),
    look("serif", 22, 36, 9.6, 400.0, false),
    look("fill", 18, 30, 8.4, 900.0, true),
    look("slam", 1, 1, 17.0, 900.0, true),
    look("glow", 18, 30, 7.8, 800.0, true),
];

pub type Word = (String, f64, f64);

pub fn find(name: &str) -> Option<&'static Look> {
    LOOKS.iter().find(|l| l.name == name)
}

pub fn names() -> String {
    let all: Vec<&str> = LOOKS.iter().map(|l| l.name).collect();
    format!("{} or {}", all[..all.len() - 1].join(", "), all[all.len() - 1])
}

pub fn whole(word: &str) -> bool {
    word.chars().any(|c| matches!(c as u32, 0x0590..=0x109f | 0x1780..=0x17ff | 0x200d | 0xfb1d..=0xfdff | 0xfe70..=0xfeff))
}

fn sign(word: &str, all: &str) -> bool {
    !word.is_empty() && word.chars().all(|c| all.contains(c))
}

pub fn glued(words: Vec<Word>) -> Vec<Word> {
    let mut out: Vec<Word> = vec![];
    let mut open: Option<Word> = None;
    for w in words {
        let w = match open.take() {
            Some(o) => {
                let gap = if w.0.starts_with(crate::lang::close_script) { "" } else { "\u{a0}" };
                (format!("{}{gap}{}", o.0, w.0), o.1, w.2)
            }
            None => w,
        };
        if sign(&w.0, "«¿¡(„“") {
            open = Some(w);
        } else if let (true, Some(last)) = (sign(&w.0, "?!:;»…,.)”"), out.last_mut()) {
            let close = last.0.trim_end_matches(['”', '’', '»']).ends_with(crate::lang::close_script);
            let gap = if sign(&w.0, "?!:;»") && !close { "\u{a0}" } else { "" };
            last.0 = format!("{}{gap}{}", last.0, w.0);
            last.2 = last.2.max(w.2);
        } else {
            out.push(w);
        }
    }
    out.extend(open);
    out
}

pub fn paired(words: Vec<Word>) -> Vec<Word> {
    let mut out: Vec<Word> = vec![];
    for w in words {
        let small = w.0.chars().filter(|c| c.is_alphanumeric()).count() < 2 && w.0.chars().all(crate::lang::close_script);
        match out.last_mut() {
            Some(l) if small && l.0.chars().all(crate::lang::close_script) && !crate::lang::stops(&l.0) && w.1 - l.2 < 0.3 => {
                l.0 += &w.0;
                l.2 = w.2;
            }
            _ => out.push(w),
        }
    }
    out
}

pub fn plain(word: &str) -> String {
    word.chars().filter(|c| c.is_alphanumeric() || crate::lang::mark_of(*c)).flat_map(char::to_lowercase).collect()
}

fn letters(word: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in word.chars() {
        match out.last_mut() {
            Some(l) if crate::lang::mark_of(c) || !c.is_alphanumeric() => l.push(c),
            _ => out.push(c.into()),
        }
    }
    out
}

fn safe(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

impl Look {
    pub fn most(&self, wide: bool) -> usize {
        if wide { self.wide } else { self.tall }
    }

    pub fn style(&self) -> (f64, f32, bool) {
        (self.size, self.weight, self.upper)
    }

    pub fn new(&self) -> bool {
        !matches!(self.name, "box" | "plain" | "karaoke" | "word")
    }

    pub fn word(&self, w: &Word, key: bool, id: &str, ink: &str, marks: &mut String) -> String {
        let (from, to) = (w.1.max(0.0), w.2.max(w.1 + 0.08));
        let text = safe(&w.0);
        let lit = format!("pf-say 0.06s {from:.3}s forwards, pf-hush 0.1s {to:.3}s forwards");
        let moved = |how: String| format!("<span style=\"animation: {how}\">{text}</span>");
        match self.name {
            "word" => moved(format!("pop 0.16s {from:.3}s both")),
            "karaoke" => moved(format!("pf-say 0.08s {from:.3}s forwards")),
            "card" | "quiet" => format!("<span>{text}</span>"),
            "build" => moved(format!("pf-lift 0.12s {from:.3}s both")),
            "pop" => moved(format!("{lit}, pf-pop 0.2s {from:.3}s both")),
            "slam" => moved(format!("pf-slam 0.2s {from:.3}s both")),
            "punch" if key => format!("<span class=\"pf-key\" style=\"animation: pf-slam 0.18s {from:.3}s both\">{text}</span>"),
            "punch" => moved(format!("pf-lift 0.12s {from:.3}s both")),
            "fill" if !whole(&w.0) => {
                let all = letters(&w.0);
                let step = (to - from) / all.len() as f64;
                all.iter().enumerate().map(|(i, l)| format!("<span style=\"animation: pf-say {:.3}s {:.3}s forwards\">{}</span>", step.max(0.03), from + step * i as f64, safe(l))).collect()
            }
            "fill" => moved(format!("pf-say {:.3}s {from:.3}s forwards", to - from)),
            "marker" => {
                *marks += &format!("<pf-mark look=\"highlight\" at=\"{from:.3}s\" time=\"0.16s\" data-said=\"1\" data-mark=\"{id}\"></pf-mark>");
                format!("<span data-mark=\"{id}\">{text}</span>")
            }
            "pill" => {
                *marks += &format!("<pf-mark look=\"highlight\" at=\"{from:.3}s\" until=\"{to:.3}s\" time=\"0.05s\" data-said=\"1\" round=\"0.26\" color=\"var(--accent, #6d3bf5)\" data-mark=\"{id}\"></pf-mark>");
                format!("<span data-mark=\"{id}\" style=\"--say: {ink}; animation: {lit}\">{text}</span>")
            }
            _ => moved(lit),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(all: &[&str]) -> Vec<String> {
        glued(all.iter().enumerate().map(|(i, w)| (w.to_string(), i as f64, i as f64 + 0.5)).collect()).into_iter().map(|w| w.0).collect()
    }

    #[test]
    fn a_sign_never_stands_alone() {
        assert_eq!(said(&["Vous", "venez", "?", "«", "Oui", "»"]), ["Vous", "venez\u{a0}?", "«\u{a0}Oui\u{a0}»"]);
        assert_eq!(said(&["Hello", ",", "you", "."]), ["Hello,", "you."]);
        assert_eq!(said(&["We", "bake"]), ["We", "bake"]);
        assert_eq!(said(&["这叫做", "“", "过度扫描”。"]), ["这叫做", "“过度扫描”。"]);
        assert_eq!(said(&["他说", "“", "过度", "”", "了"]), ["他说", "“过度”", "了"]);
        assert_eq!(said(&["过度", "!"]), ["过度!"]);
        assert_eq!(said(&["“", "Hello", "”"]), ["“\u{a0}Hello”"]);
        let small = paired([("焼きたて", 0.0), ("の", 0.5), ("パン", 1.0), ("を", 1.5)].map(|(w, t)| (w.to_string(), t, t + 0.4)).to_vec());
        assert_eq!(small.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["焼きたての", "パンを"]);
    }

    #[test]
    fn letters_keep_their_marks() {
        assert_eq!(letters("cafe\u{301}!"), ["c", "a", "f", "e\u{301}!"]);
        assert!(whole("خبز") && whole("रोटी") && !whole("Straße"));
    }
}
