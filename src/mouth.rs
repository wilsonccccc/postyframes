#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouth {
    pub open: f64,
    pub wide: f64,
    pub shut: f64,
    pub bite: f64,
    pub tongue: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bit {
    pub sound: char,
    pub from: f64,
    pub to: f64,
    pub much: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Speech {
    pub bits: Vec<Bit>,
    pub nods: Vec<f64>,
}

const LEAD: f64 = 0.05;
const SOFT: f64 = 0.065;
const EARLY: f64 = 0.06;
const TURN: f64 = 0.05;
const HELD: f64 = 0.12;
const RELAXED: f64 = 0.35;

type Rules = &'static [(&'static str, &'static str)];

const PLAIN: Rules = &[
    ("a", "A"), ("à", "A"), ("á", "A"), ("â", "A"), ("ã", "A"), ("å", "O"), ("ä", "E"), ("æ", "E"),
    ("e", "E"), ("é", "E"), ("è", "E"), ("ê", "E"), ("ë", "E"),
    ("i", "I"), ("í", "I"), ("ì", "I"), ("î", "I"), ("ï", "I"), ("y", "I"), ("j", "I"),
    ("o", "O"), ("ó", "O"), ("ò", "O"), ("ô", "O"), ("õ", "O"), ("ö", "O"), ("ø", "O"), ("œ", "O"),
    ("u", "U"), ("ú", "U"), ("ù", "U"), ("û", "U"), ("ü", "U"),
    ("b", "P"), ("p", "P"), ("m", "P"), ("bb", "P"), ("pp", "P"), ("mm", "P"), ("f", "F"), ("ff", "F"), ("v", "F"), ("w", "W"),
    ("t", "T"), ("d", "T"), ("s", "T"), ("z", "T"), ("n", "T"), ("c", "K"), ("ç", "T"), ("ñ", "I"), ("ß", "T"),
    ("tt", "T"), ("dd", "T"), ("ss", "T"), ("nn", "T"), ("zz", "T"), ("cc", "K"),
    ("l", "L"), ("ll", "L"), ("r", "R"), ("rr", "R"), ("k", "K"), ("g", "K"), ("gg", "K"), ("q", "K"), ("x", "KT"), ("h", ""), ("ph", "F"), ("th", "T"),
];

const ENGLISH: Rules = &[
    ("^the$", "TA"), ("^you$", "IU"), ("^to$", "TU"), ("^do$", "TU"), ("^who$", "U"), ("^two$", "TU"), ("^of$", "AF"), ("^one$", "WAT"), ("^once$", "WATT"),
    ("^are$", "AR"), ("^have$", "AF"), ("^give$", "KIF"), ("^love", "LAF"), ("^some", "TAP"), ("^come", "KAP"), ("^was$", "WAT"), ("^what", "WAT"),
    ("^be$", "PI"), ("^he$", "I"), ("^she$", "SI"), ("^we$", "WI"), ("^me$", "PI"), ("^go$", "KOU"), ("^so$", "TOU"), ("^no$", "TOU"), ("^said$", "TET"),
    ("^i$", "AI"), ("^my$", "PAI"), ("^by$", "PAI"), ("^why$", "WAI"), ("^eye", "AI"), ("^enough", "ITAF"), ("^though$", "TOU"), ("^through$", "TRU"), ("laugh", "LAF"), ("cough", "KOF"), ("rough", "RAF"), ("tough", "TAF"),
    ("^people", "PIPL"), ("^welcome", "WELKAP"), ("^pa$", "PA"), ("^ma$", "PA"), ("^la$", "LA"), ("^spa$", "TPA"), ("^papa", "PAPA"), ("^mama", "PAPA"), ("^father", "FATR"), ("^nobody", "TOUPATI"), ("^somebody", "TAPATI"), ("^women", "WIPIT"), ("^there", "TER"), ("^their", "TER"), ("^where", "WER"), ("^were$", "WR"), ("^your", "IOR"), ("^our", "AUR"), ("^any", "ETI"), ("^many", "PETI"),
    ("a~", "EI"), ("i~", "AI"), ("o~", "OU"), ("u~", "U"), ("e~", "I"), ("y~", "AI"),
    ("e$", ""), ("es$", "T"), ("ed$", "T"), ("ted$", "TET"), ("ded$", "TET"), ("le$", "L"),
    ("ee", "I"), ("ea", "I"), ("ie", "I"), ("ei", "EI"), ("ey", "I"), ("ai", "EI"), ("ay", "EI"), ("igh", "AI"), ("eigh", "EI"), ("oy", "OI"), ("oi", "OI"),
    ("oo", "U"), ("ou", "AU"), ("ow", "OU"), ("own$", "AUT"), ("^how", "AU"), ("^now", "TAU"), ("oa", "OU"), ("oe", "OU"), ("o$", "OU"), ("ould", "UT"), ("ough", "OU"), ("ought", "OT"), ("ew", "U"), ("ue", "U"), ("au", "O"), ("aw", "O"), ("all", "OL"),
    ("ar", "AR"), ("er", "R"), ("ir", "R"), ("ur", "R"), ("or", "OR"), ("ear", "IR"), ("air", "ER"), ("our", "OR"),
    ("a", "E"), ("u", "A"), ("o", "A"), ("^un", "AT"), ("y$", "I"), ("^y", "I"), ("j", "S"),
    ("sh", "S"), ("ch", "S"), ("tch", "S"), ("tion", "SET"), ("sion", "SET"), ("cious", "SAT"), ("tious", "SAT"), ("ge", "S"), ("gi", "SI"), ("dge", "S"), ("^ge", "KE"), ("^gi", "KI"), ("ture", "SR"), ("ce", "T"), ("ci", "TI"), ("cy", "TI"),
    ("wh", "W"), ("^wr", "R"), ("^kn", "T"), ("mb$", "P"), ("gh", ""), ("ng", "K"), ("ck", "K"), ("qu", "KW"), ("bt$", "T"), ("^ps", "T"),
];

const GERMAN: Rules = &[
    ("sch", "S"), ("ch", "K"), ("tsch", "S"), ("chs", "KT"), ("ck", "K"), ("^st", "ST"), ("^sp", "SP"), ("tz", "T"), ("pf", "PF"), ("qu", "KF"), ("w", "F"), ("v", "F"), ("dt", "T"),
    ("ei", "AI"), ("ai", "AI"), ("ey", "AI"), ("ay", "AI"), ("ie", "I"), ("eu", "OI"), ("äu", "OI"), ("au", "AU"), ("aa", "A"), ("ee", "E"), ("oo", "O"), ("ah", "A"), ("eh", "E"), ("ih", "I"), ("oh", "O"), ("uh", "U"), ("öh", "O"), ("üh", "U"), ("äh", "E"), ("ieh", "I"),
    ("er$", "A"), ("y", "U"), ("ung$", "UK"), ("tion", "TIOT"), ("ö", "O"),
];

const DUTCH: Rules = &[
    ("sch", "TK"), ("ch", "K"), ("ck", "K"), ("w", "F"), ("v", "F"), ("oe", "U"), ("ie", "I"), ("ui", "AU"), ("ij", "EI"), ("ei", "EI"), ("eu", "O"), ("ou", "AU"), ("au", "AU"), ("aa", "A"), ("ee", "E"), ("oo", "O"), ("uu", "U"), ("en$", "E"), ("tie$", "TI"), ("ng", "K"), ("qu", "KF"),
];

const SPANISH: Rules = &[
    ("ll", "I"), ("ch", "S"), ("qu", "K"), ("gue", "KE"), ("gui", "KI"), ("güe", "KWE"), ("güi", "KWI"), ("v", "P"), ("j", "K"), ("ge", "KE"), ("gi", "KI"), ("ce", "TE"), ("ci", "TI"), ("hue", "WE"), ("^y$", "I"),
    ("ia", "IA"), ("ie", "IE"), ("io", "IO"), ("ua", "WA"), ("ue", "WE"), ("ui", "WI"), ("uo", "WO"),
];

const ITALIAN: Rules = &[
    ("ch", "K"), ("gh", "K"), ("gli", "LI"), ("glia", "LA"), ("glie", "LE"), ("glio", "LO"), ("gn", "I"), ("ce", "SE"), ("ci", "SI"), ("cia", "SA"), ("cio", "SO"), ("ciu", "SU"), ("ggi", "SI"), ("gge", "SE"), ("cci", "SI"), ("cce", "SE"), ("ge", "SE"), ("gi", "SI"), ("gia", "SA"), ("gio", "SO"), ("giu", "SU"), ("sce", "SE"), ("sci", "SI"), ("scia", "SA"), ("scio", "SO"), ("qu", "KW"),
    ("ua", "WA"), ("ue", "WE"), ("ui", "WI"), ("uo", "WO"),
];

const PORTUGUESE: Rules = &[
    ("ch", "S"), ("x", "S"), ("lh", "L"), ("nh", "I"), ("qu", "K"), ("qua", "KWA"), ("gue", "KE"), ("gui", "KI"), ("j", "S"), ("ge", "SE"), ("gi", "SI"), ("ce", "TE"), ("ci", "TI"), ("ou", "O"), ("ão", "AU"), ("õe", "OI"), ("ãe", "AI"),
    ("o$", "U"), ("os$", "UT"), ("e$", "I"), ("es$", "IT"), ("am$", "AU"), ("em$", "EI"),
    ("am+", "A"), ("em+", "E"), ("im+", "I"), ("om+", "O"), ("um+", "U"), ("an+", "AT"), ("en+", "ET"), ("in+", "IT"), ("on+", "OT"), ("un+", "UT"),
];

const FRENCH: Rules = &[
    ("ou", "U"), ("où", "U"), ("oi", "WA"), ("oî", "WA"), ("oy", "WA"), ("au", "O"), ("eau", "O"), ("eaux$", "O"), ("aux$", "O"), ("ai", "E"), ("aî", "E"), ("ei", "E"), ("eu", "U"), ("œu", "U"), ("oeu", "U"), ("oui", "WI"), ("ui", "WI"),
    ("ch", "S"), ("j", "S"), ("ge", "SE"), ("gi", "SI"), ("gn", "I"), ("qu", "K"), ("gu", "K"), ("ce", "TE"), ("ci", "TI"), ("ill", "I"), ("ille$", "I"), ("ail$", "AI"), ("aille", "AI"), ("eil$", "EI"), ("ville", "FIL"), ("tion", "TIO"),
    ("am+", "A"), ("em+", "A"), ("im+", "E"), ("om+", "O"), ("um+", "E"), ("an+", "A"), ("en+", "A"), ("in+", "E"), ("on+", "O"), ("un+", "E"), ("ain+", "E"), ("ein+", "E"), ("aim+", "E"), ("ien+", "IE"), ("oin+", "WE"),
    ("e$", ""), ("es$", ""), ("ent$", "A"), ("s$", ""), ("t$", ""), ("d$", ""), ("x$", ""), ("z$", ""), ("p$", ""), ("ts$", ""), ("ds$", ""), ("ps$", ""), ("er$", "E"), ("ez$", "E"), ("et$", "E"), ("^les$", "LE"), ("^des$", "TE"), ("^mes$", "PE"), ("^est$", "E"), ("^et$", "E"), ("^monsieur$", "PUTIU"), ("^le$", "LU"), ("^de$", "TU"), ("^je$", "SU"), ("^ne$", "TU"), ("^ce$", "TU"), ("^que$", "KU"), ("^me$", "PU"), ("^se$", "TU"), ("^te$", "TU"),
];

const HINDI: Rules = &[
    ("प", "PA"), ("फ", "FA"), ("ब", "PA"), ("भ", "PA"), ("म", "PA"), ("व", "FA"), ("ल", "LA"), ("र", "RA"), ("श", "SA"), ("ष", "SA"), ("च", "SA"), ("छ", "SA"), ("ज", "SA"), ("झ", "SA"), ("य", "IA"), ("ह", "A"),
    ("क", "KA"), ("ख", "KA"), ("ग", "KA"), ("घ", "KA"), ("ङ", "KA"), ("ट", "TA"), ("ठ", "TA"), ("ड", "TA"), ("ढ", "TA"), ("ण", "TA"), ("त", "TA"), ("थ", "TA"), ("द", "TA"), ("ध", "TA"), ("न", "TA"), ("स", "TA"), ("ञ", "IA"),
    ("अ", "A"), ("आ", "A"), ("इ", "I"), ("ई", "I"), ("उ", "U"), ("ऊ", "U"), ("ए", "E"), ("ऐ", "E"), ("ओ", "O"), ("औ", "O"), ("ऋ", "RI"),
    ("ा", "/A"), ("ि", "/I"), ("ी", "/I"), ("ु", "/U"), ("ू", "/U"), ("े", "/E"), ("ै", "/E"), ("ो", "/O"), ("ौ", "/O"), ("ृ", "/RI"), ("्", "/"), ("ं", ""), ("ँ", ""), ("़", ""), ("ः", ""),
];

fn rules(lang: &str) -> Rules {
    match crate::lang::base(lang).as_str() {
        "de" => GERMAN,
        "nl" => DUTCH,
        "es" => SPANISH,
        "it" => ITALIAN,
        "pt" => PORTUGUESE,
        "fr" => FRENCH,
        "hi" => HINDI,
        _ => ENGLISH,
    }
}

fn vowel(c: char) -> bool {
    "aeiouyàáâãäåæèéêëìíîïòóôõöøœùúûü".contains(c)
}

fn fits(rule: &str, all: &[char], i: usize) -> Option<usize> {
    let first = rule.starts_with('^');
    let body = rule.trim_start_matches('^').trim_end_matches(['$', '+', '~']);
    if first && i > 0 || !body.chars().enumerate().all(|(k, c)| all.get(i + k) == Some(&c)) {
        return None;
    }
    let n = body.chars().count();
    let rest = &all[(i + n).min(all.len())..];
    let ok = match rule.chars().last() {
        Some('$') => rest.is_empty(),
        Some('+') => rest.first().is_none_or(|c| !vowel(*c) && *c != 'h' && Some(c) != all.get(i + n - 1)),
        Some('~') => matches!(rest, [c, 'e'] | [c, 'e', 's' | 'd' | 'r'] if !vowel(*c) && !['x', 'w', 'r'].contains(c)),
        _ => true,
    };
    ok.then_some(n)
}

pub fn sounds(word: &str, lang: &str) -> String {
    let all: Vec<char> = word.to_lowercase().chars().filter(|c| c.is_alphabetic() || ('\u{900}'..'\u{980}').contains(c)).collect();
    let (own, mut out, mut i) = (rules(lang), String::new(), 0);
    while i < all.len() {
        let rank = |r: &str, n: usize| n * 4 + r.starts_with('^') as usize + if r.ends_with('$') { 2 } else { r.ends_with(['+', '~']) as usize };
        let best = own.iter().map(|r| (1, r)).chain(PLAIN.iter().map(|r| (0, r))).filter_map(|(o, r)| fits(r.0, &all, i).map(|n| (rank(r.0, n) * 2 + o, n, r.1))).max_by_key(|b| b.0);
        let Some((_, n, s)) = best else {
            out.push_str(if out.ends_with('A') { "KA" } else { "A" });
            i += 1;
            continue;
        };
        let s = s.strip_prefix('/').inspect(|_| if out.ends_with('A') { out.pop(); }).unwrap_or(s);
        out.push_str(s);
        i += n;
    }
    let mut one = String::new();
    out.chars().for_each(|c| if !one.ends_with(c) { one.push(c) });
    one
}

fn long(c: char) -> f64 {
    match c {
        'A' | 'O' => 1.1,
        'E' | 'I' | 'U' => 1.0,
        'S' => 0.75,
        'P' | 'F' => 0.65,
        _ => 0.5,
    }
}

fn shape(c: char) -> Mouth {
    let m = |open: f64, wide: f64, tongue: f64| Mouth { open, wide, tongue, ..Default::default() };
    match c {
        'A' => m(1.0, 0.1, 0.0),
        'E' => m(0.55, 0.5, 0.0),
        'I' => m(0.3, 0.9, 0.0),
        'O' => m(0.62, -0.6, 0.0),
        'U' => m(0.28, -1.0, 0.0),
        'W' => m(0.14, -0.95, 0.0),
        'R' => m(0.34, -0.3, 0.0),
        'S' => m(0.27, -0.5, 0.0),
        'L' => m(0.4, 0.2, 1.0),
        'T' => m(0.27, 0.35, 0.25),
        'K' => m(0.42, 0.15, 0.0),
        'F' => m(0.12, 0.15, 0.0),
        'P' => m(0.03, 0.05, 0.0),
        '~' => m(0.08, 0.0, 0.0),
        _ => Mouth::default(),
    }
}

fn soft(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Speech {
    pub fn new(words: &[(String, f64, f64)], lang: &str) -> Speech {
        let (mut bits, mut nods): (Vec<Bit>, Vec<f64>) = (vec![], vec![]);
        for (w, from, to) in words {
            let full = if w.chars().any(|c| c.is_ascii_digit()) { crate::spoken::spoken(w, if crate::lang::base(lang) == "en" { crate::spoken::ENGLISH } else { lang }) } else { w.clone() };
            let all: String = full.split_whitespace().map(|p| sounds(p, lang)).collect();
            if all.is_empty() || to <= from {
                continue;
            }
            let from = bits.last().map_or(*from, |b| from.max(b.to.min(*to - 0.02)));
            if let Some(b) = bits.last_mut() {
                let gap = from - b.to;
                if gap > 0.0 && gap < HELD {
                    b.to = from;
                } else if gap > 0.0 {
                    let (a, z) = (b.to, from);
                    bits.push(Bit { sound: if gap < RELAXED { '~' } else { '-' }, from: a, to: z, much: 1.0 });
                }
            }
            let n = all.chars().count();
            let own = |(i, c): (usize, char)| long(c) * if i + 2 >= n && n > 2 { 1.25 } else { 1.0 };
            let sum: f64 = all.chars().enumerate().map(own).sum();
            let much = if full.chars().count() < 4 { 0.72 } else { 1.0 };
            let mut at = from;
            for (i, c) in all.chars().enumerate() {
                let next = at + own((i, c)) / sum * (to - from);
                bits.push(Bit { sound: c, from: at, to: next, much });
                at = next;
            }
            if full.chars().count() >= 6 && nods.last().is_none_or(|l| from - l > 1.3) {
                nods.push(from + (to - from) * 0.3);
            }
        }
        Speech { bits, nods }
    }

    fn raw(&self, t: f64) -> Mouth {
        let i = self.bits.partition_point(|b| b.to <= t);
        match self.bits.get(i).filter(|b| b.from <= t) {
            Some(b) => {
                let m = shape(b.sound);
                Mouth { open: m.open * b.much, wide: m.wide * (0.4 + 0.6 * b.much), ..m }
            }
            None => Mouth::default(),
        }
    }

    fn firm(&self, sound: char, t: f64) -> f64 {
        let i = self.bits.partition_point(|b| b.to < t - 0.3);
        self.bits[i..].iter().take_while(|b| b.from < t + 0.3).filter(|b| b.sound == sound).map(|b| {
            let (a, z) = (b.from - EARLY, (b.to - 0.025).max(b.from + 0.03));
            soft((t - a) / TURN + 1.0).min(soft((z - t) / TURN + 1.0))
        }).fold(0.0, f64::max)
    }

    pub fn at(&self, t: f64) -> Mouth {
        let mut all = Mouth::default();
        let mut sum = 0.0;
        for k in -6..=6 {
            let x = k as f64 / 7.0;
            let w = 1.0 - x.abs();
            let m = self.raw(t + LEAD + x * SOFT);
            (all.open, all.wide, all.tongue, sum) = (all.open + w * m.open, all.wide + w * m.wide, all.tongue + w * m.tongue, sum + w);
        }
        let shut = self.firm('P', t);
        let bite = self.firm('F', t) * (1.0 - shut);
        let free = 1.0 - shut.max(bite);
        Mouth { open: all.open / sum * free + 0.1 * bite, wide: all.wide / sum, tongue: all.tongue / sum * free, shut, bite }
    }

    pub fn share(&self, sounds: &str, t: f64) -> f64 {
        let (mut all, mut sum) = (0.0, 0.0);
        for k in -6..=6 {
            let x = k as f64 / 7.0;
            let w = 1.0 - x.abs();
            let at = t + LEAD + x * SOFT;
            let i = self.bits.partition_point(|b| b.to <= at);
            all += self.bits.get(i).filter(|b| b.from <= at && sounds.contains(b.sound)).map_or(0.0, |b| w * b.much);
            sum += w;
        }
        all / sum
    }

    pub fn weight(&self, face: Face, t: f64) -> f64 {
        let m = self.at(t);
        let free = 1.0 - m.shut.max(m.bite);
        match face {
            Face::Sounds("P") => m.shut,
            Face::Sounds("F") => m.bite,
            Face::Sounds(s) => self.share(s, t) * free,
            Face::Half(s) => self.share(s, t) * free * 0.5,
            Face::Blink => blink(t),
            Face::Jaw => 0.55 * m.open,
            Face::Pucker => 0.75 * (-m.wide).max(0.0) * free,
            Face::Funnel => 0.5 * (-m.wide).max(0.0) * m.open,
            Face::Stretch => 0.3 * m.wide.max(0.0) * free,
            Face::Press => 0.5 * m.shut,
            Face::Under => 0.7 * m.bite,
            Face::Upper => 0.35 * m.bite,
            Face::Brow => 0.5 * self.nod(t),
            Face::Rest => 1.0 - (m.open * 6.0 + m.shut + m.bite).min(1.0),
            Face::Smile => 0.18 * (1.0 - (m.open * 6.0 + m.shut + m.bite).min(1.0)),
        }
    }

    pub fn sway(&self, t: f64) -> [f64; 3] {
        let on = |a: f64, b: f64| (t * std::f64::consts::TAU * a + b).sin();
        [1.2 * on(0.27, 0.0) + 0.7 * on(0.61, 1.0) + 4.0 * self.nod(t), 2.2 * on(0.19, 2.0) + 1.0 * on(0.47, 0.5), 1.0 * on(0.23, 1.3)]
    }

    pub fn nod(&self, t: f64) -> f64 {
        self.nods.iter().map(|n| (t - n + 0.12) / 0.38).filter(|x| (0.0..1.0).contains(x)).map(|x| (x * std::f64::consts::PI).sin()).fold(0.0, f64::max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Sounds(&'static str),
    Half(&'static str),
    Blink,
    Jaw,
    Pucker,
    Funnel,
    Stretch,
    Press,
    Under,
    Upper,
    Brow,
    Smile,
    Rest,
}

fn blink(t: f64) -> f64 {
    let gap = 2.7;
    let k = (t / gap).floor();
    let late = (k * 12.9898).sin().abs() * 0.9;
    let x = (t - k * gap - late - 0.4) / 0.16;
    if (0.0..1.0).contains(&x) { (x * std::f64::consts::PI).sin().powf(0.6) } else { 0.0 }
}

fn plain(name: &str) -> String {
    let low = name.rsplit(['.', ':']).next().unwrap_or(name).to_lowercase();
    ["viseme_", "vrc_v_", "v_", "fcl_mth_", "mth_"].iter().find_map(|p| low.strip_prefix(p)).unwrap_or(&low).to_string()
}

pub fn faces(names: &[String]) -> Vec<Option<Face>> {
    const VISEMES: [(&str, Face); 14] = [("pp", Face::Sounds("P")), ("ff", Face::Sounds("F")), ("dd", Face::Half("T")), ("ss", Face::Half("T")), ("kk", Face::Sounds("K")), ("ch", Face::Sounds("S")), ("nn", Face::Sounds("L")), ("rr", Face::Sounds("R")), ("aa", Face::Sounds("A")), ("e", Face::Sounds("E")), ("ee", Face::Sounds("E")), ("oh", Face::Sounds("O")), ("o", Face::Sounds("O")), ("ou", Face::Sounds("UW"))];
    const MORE: [(&str, Face); 4] = [("sil", Face::Rest), ("i", Face::Sounds("I")), ("ih", Face::Sounds("I")), ("u", Face::Sounds("UW"))];
    const APPLE: [(&str, Face); 10] = [("jawopen", Face::Jaw), ("mouthpucker", Face::Pucker), ("mouthfunnel", Face::Funnel), ("mouthstretchleft", Face::Stretch), ("mouthstretchright", Face::Stretch), ("mouthpressleft", Face::Press), ("mouthpressright", Face::Press), ("mouthrolllower", Face::Under), ("mouthupperupleft", Face::Upper), ("mouthupperupright", Face::Upper)];
    const ALWAYS: [(&str, Face); 9] = [("eyeblinkleft", Face::Blink), ("eyeblinkright", Face::Blink), ("blink", Face::Blink), ("vrc_blink", Face::Blink), ("eyesclosed", Face::Blink), ("fcl_eye_close", Face::Blink), ("browinnerup", Face::Brow), ("mouthsmileleft", Face::Smile), ("mouthsmileright", Face::Smile)];
    const VOWELS: [(&str, Face); 1] = [("a", Face::Sounds("A"))];
    let all: Vec<String> = names.iter().map(|n| plain(n)).collect();
    let has = |n: &str| all.iter().any(|a| a == n);
    let own: Vec<(&str, Face)> = if has("pp") {
        [&VISEMES[..], &MORE].concat()
    } else if has("jawopen") {
        APPLE.to_vec()
    } else if has("aa") && has("ou") || has("a") && has("i") && has("o") {
        [&VOWELS[..], &VISEMES[8..], &MORE].concat()
    } else {
        return vec![None; names.len()];
    };
    all.iter().map(|n| own.iter().chain(&ALWAYS).find(|o| o.0 == n).map(|o| o.1)).collect()
}

pub fn spans(says: &str) -> Result<Vec<(f64, f64)>, String> {
    let says = says.trim();
    if says == "voice" {
        return Ok(vec![(f64::NEG_INFINITY, f64::INFINITY)]);
    }
    says.split('|').map(|p| {
        p.trim().split_once('-').and_then(|(a, b)| Some((crate::style::seconds(a.trim()).ok()?, crate::style::seconds(b.trim()).ok()?))).filter(|(a, b)| b > a).ok_or(format!("says=\"{says}\": write says=\"voice\", and the mouth follows all that is said in this scene, or the times when this one speaks, says=\"0s-2.4s | 5s-7s\""))
    }).collect()
}

pub fn within(words: &[(String, f64, f64)], spans: &[(f64, f64)]) -> Vec<(String, f64, f64)> {
    words.iter().filter(|w| spans.iter().any(|s| (w.1 + w.2) / 2.0 > s.0 && (w.1 + w.2) / 2.0 < s.1)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn say(text: &str) -> Vec<(String, f64, f64)> {
        let mut t = 0.4;
        text.split_whitespace().map(|w| {
            let from = t;
            t += 0.09 + 0.055 * w.chars().count() as f64;
            let to = t;
            t += if w.ends_with(['.', ',', '?']) { 0.5 } else { 0.0 };
            (w.to_string(), from, to)
        }).collect()
    }

    #[test]
    fn letters_become_the_sounds_a_mouth_shows() {
        for (lang, word, want) in [
            ("en", "phone", "FOUT"), ("en", "pa", "PA"), ("en", "father", "FATR"), ("en", "make", "PEIK"), ("en", "through", "TRU"), ("en", "shop", "SAP"), ("en", "of", "AF"), ("en", "climb", "KLIP"), ("en", "knee", "TI"),
            ("de", "Schwein", "SFAIT"), ("de", "vier", "FIR"), ("de", "Apfel", "APFEL"), ("de", "Häuser", "OITA"),
            ("es", "vino", "PITO"), ("es", "queso", "KETO"), ("es", "llave", "IAPE"), ("es", "hola", "OLA"),
            ("fr", "bon", "PO"), ("fr", "bonne", "POT"), ("fr", "temps", "TA"), ("fr", "beaucoup", "POKU"), ("fr", "champagne", "SAPAI"),
            ("pt", "bom", "PO"), ("pt", "tempo", "TEPU"), ("pt", "homem", "OPEI"), ("pt", "chuva", "SUFA"),
            ("it", "ciao", "SAO"), ("it", "chiave", "KIAFE"), ("it", "famiglia", "FAPILA"),
            ("nl", "goed", "KUT"), ("nl", "water", "FATER"), ("hi", "नमस्ते", "TAPATE"),
        ] {
            assert_eq!(sounds(word, lang), want, "{lang} {word}");
        }
    }

    #[test]
    fn lips_close_on_every_m_b_and_p_and_open_on_every_a() {
        for (lang, text) in [("en", "My mother bought a big map of Bombay, maybe because people wanted more proof."), ("de", "Meine Mutter hat am Abend einen Apfel und Birnen probiert."), ("es", "Mi amigo bebe vino en Bogotá, pero mañana trabaja."), ("fr", "Papa boit un bon café, maman mange une pomme.")] {
            let s = Speech::new(&say(text), lang);
            let shut: Vec<&Bit> = s.bits.iter().filter(|b| b.sound == 'P').collect();
            assert!(shut.len() > 5, "{lang}");
            for b in shut {
                let m = s.at(b.from);
                assert!(m.shut > 0.99 && m.open < 0.01, "{lang} at {:.2}: {m:?}", b.from);
                let held = (0..60).map(|i| b.from - 0.15 + i as f64 * 0.005).filter(|t| s.at(*t).shut > 0.9).count() as f64 * 0.005;
                assert!(held >= 0.07, "{lang} at {:.2}: closed for only {held:.3} s", b.from);
            }
            for b in s.bits.iter().filter(|b| b.sound == 'A' && b.much == 1.0 && b.to - b.from > 0.09) {
                let most = (0..20).map(|i| s.at(b.from + (b.to - b.from) * i as f64 / 20.0).open).fold(0.0, f64::max);
                assert!(most > 0.45, "{lang} at {:.2}: only {most:.2} open", b.from);
            }
        }
    }

    #[test]
    fn the_mouth_rests_in_a_pause_and_never_jumps() {
        let words = say("Wait here, please. Then we go.");
        let s = Speech::new(&words, "en");
        let (a, b) = (words[1].2, words[2].1);
        assert!(b - a > 0.4 && s.at((a + b) / 2.0).open < 0.01, "{:?}", s.at((a + b) / 2.0));
        assert!(s.at(0.0) == Mouth::default() && s.at(99.0) == Mouth::default());
        let mut last = s.at(0.0);
        for i in 1..600 {
            let m = s.at(i as f64 / 120.0);
            assert!((m.open - last.open).abs() < 0.3 && (m.wide - last.wide).abs() < 0.4, "at {:.3}: {last:?} {m:?}", i as f64 / 120.0);
            last = m;
        }
    }

    #[test]
    fn a_model_is_known_by_the_names_of_its_shapes() {
        let of = |names: &[&str]| faces(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        assert_eq!(of(&["viseme_PP", "viseme_aa", "jawOpen", "eyeBlinkLeft", "noseSneerLeft"]), [Some(Face::Sounds("P")), Some(Face::Sounds("A")), None, Some(Face::Blink), None]);
        assert_eq!(of(&["blendShape1.vrc_v_pp", "blendShape1.vrc_v_ou", "blendShape1.vrc_blink", "blendShape1.vrc_v_sil"]), [Some(Face::Sounds("P")), Some(Face::Sounds("UW")), Some(Face::Blink), Some(Face::Rest)]);
        assert_eq!(of(&["jawOpen", "mouthPucker"]), [Some(Face::Jaw), Some(Face::Pucker)]);
        assert_eq!(of(&["Fcl_MTH_A", "Fcl_MTH_I", "Fcl_MTH_U", "Fcl_MTH_E", "Fcl_MTH_O"]), ["A", "I", "UW", "E", "O"].map(|s| Some(Face::Sounds(s))));
        assert!(of(&["fat", "thin"]).iter().all(Option::is_none));
    }

    #[test]
    fn shapes_of_a_model_add_up_to_one_mouth() {
        let s = Speech::new(&say("My mother bought a big map of five warm rivers."), "en");
        let all = ["P", "F", "K", "S", "L", "R", "A", "E", "O", "I", "UW"];
        for i in 0..400 {
            let t = i as f64 * 0.01;
            let sum: f64 = all.iter().map(|x| s.weight(Face::Sounds(x), t)).sum::<f64>() + 2.0 * s.weight(Face::Half("T"), t);
            assert!((-1e-9..1.35).contains(&sum), "{sum} at {t}");
        }
        assert!((0..3000).filter(|i| blink(*i as f64 * 0.01) > 0.8).count() > 60);
    }

    #[test]
    fn two_who_speak_share_the_words_by_time() {
        let words = say("One two three four");
        assert_eq!(within(&words, &spans(&format!("0s-{}s", words[1].2)).unwrap()).len(), 2);
        assert!(spans("voice").unwrap().len() == 1 && spans("me").is_err() && spans("3s-2s").is_err());
    }

    #[test]
    fn a_number_is_spoken_as_words() {
        for lang in ["en", "en-GB", "de"] {
            let s = Speech::new(&[("5".into(), 1.0, 1.4)], lang);
            assert!(s.bits.iter().filter(|b| b.sound == 'F').count() == 2, "{lang}: {:?}", s.bits);
        }
    }
}
