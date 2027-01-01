use crate::parts::{Get, attrs, tag_end};
use std::{collections::HashMap, sync::OnceLock};

pub const OWN: &str = "text x y size width text-anchor hand from time at ease";
const HANDS: [&str; 2] = ["script", "plain"];
const LIKE: &str = "<write id=\"name\" text=\"Darnwell\" x=\"540\" y=\"1500\" size=\"240\" text-anchor=\"middle\" stroke=\"#d8432f\" stroke-width=\"14\" at=\"5s\" time=\"2s\"/> in an <svg>";

type P = [f64; 2];
type Glyph = (f64, Vec<Vec<P>>);

fn glyphs() -> &'static HashMap<(usize, char), Glyph> {
    static ALL: OnceLock<HashMap<(usize, char), Glyph>> = OnceLock::new();
    ALL.get_or_init(|| include_str!("../assets/pens.txt").lines().filter_map(|l| {
        let mut w = l.splitn(4, ' ');
        let own = w.next()?;
        let hand = HANDS.iter().position(|h| *h == own)?;
        let sign = char::from_u32(w.next()?.parse().ok()?)?;
        let wide = w.next()?.parse().ok()?;
        let strokes = w.next().unwrap_or("").split('|').map(|s| s.split(' ').filter_map(|p| { let (x, y) = p.split_once(',')?; Some([x.parse().ok()?, y.parse().ok()?]) }).collect::<Vec<P>>()).filter(|s| !s.is_empty()).collect();
        Some(((hand, sign), (wide, strokes)))
    }).collect())
}

fn far(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn over(end: P, s: &[P]) -> Option<Vec<P>> {
    let first = &s[..s.len().div_ceil(2)];
    let k = (0..first.len()).min_by(|a, b| far(end, s[*a]).total_cmp(&far(end, s[*b])))?;
    let k = if far(end, s[0]) < far(end, s[k]) + 40.0 { 0 } else { k };
    let close = far(end, s[k]) < 240.0 && (end[1] - s[k][1]).abs() < 190.0 && end[0] < s[k][0] + 60.0;
    close.then(|| s[1..=k].iter().rev().copied().collect())
}

fn strokes(text: &str, hand: usize) -> Result<(Vec<Vec<P>>, f64), String> {
    let (mut all, mut later, mut x): (Vec<Vec<P>>, Vec<Vec<P>>, f64) = (vec![], vec![], 0.0);
    let mut lost = vec![];
    for c in text.chars() {
        let c = match c { '\u{2019}' => '\'', '\u{2013}' | '\u{2014}' => '-', c if c.is_whitespace() => ' ', c => c };
        if c == ' ' {
            all.append(&mut later);
        }
        let Some((wide, own)) = glyphs().get(&(hand, c)) else {
            lost.push(c);
            continue;
        };
        for (k, s) in own.iter().enumerate() {
            let s: Vec<P> = s.iter().map(|p| [p[0] + x, p[1]]).collect();
            let near = |to: f64| all.last().and_then(|l| l.last()).is_some_and(|e| far(*e, s[0]) < to && e[0] < s[0][0] + 60.0);
            if k == 0 && hand == 0 && let Some(back) = all.last().and_then(|l| l.last()).and_then(|e| over(*e, &s)) {
                all.last_mut().into_iter().for_each(|l| l.extend(back.iter().chain(&s)));
                continue;
            }
            let goes = k > 0 && near(90.0);
            if goes {
                all.last_mut().into_iter().for_each(|l| l.extend(&s));
            } else if k > 0 && hand == 0 {
                later.push(s);
            } else {
                all.push(s);
            }
        }
        x += wide;
    }
    all.append(&mut later);
    if lost.is_empty() { Ok((all, x)) } else { Err(format!("text=\"{text}\" has {}, which this hand cannot write. It writes the letters of western European languages, numbers and the usual signs; for others take <text> or <h1>", lost.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(" "))) }
}

fn smooth(s: &[P]) -> String {
    let mut s = s.to_vec();
    s.dedup_by(|a, b| far(*a, *b) < 0.4);
    let mut d = format!("M{:.1} {:.1}", s[0][0], s[0][1]);
    if s.len() == 1 {
        return d + &format!("l0.1 0");
    }
    let way = |k: usize| -> Option<P> {
        if k == 0 || k + 1 == s.len() {
            return None;
        }
        let (a, b) = ([s[k][0] - s[k - 1][0], s[k][1] - s[k - 1][1]], [s[k + 1][0] - s[k][0], s[k + 1][1] - s[k][1]]);
        let (m, n) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
        let same = (a[0] * b[0] + a[1] * b[1]) / (m * n);
        let (u, v) = (a[0] / m + b[0] / n, a[1] / m + b[1] / n);
        let long = u.hypot(v);
        (same > 0.35).then(|| [u / long, v / long])
    };
    for k in 1..s.len() {
        let (a, b) = (s[k - 1], s[k]);
        let third = far(a, b) / 3.0;
        let (p, q) = (way(k - 1), way(k));
        let c = p.map_or([a[0] + (b[0] - a[0]) / 3.0, a[1] + (b[1] - a[1]) / 3.0], |w| [a[0] + w[0] * third, a[1] + w[1] * third]);
        let e = q.map_or([b[0] - (b[0] - a[0]) / 3.0, b[1] - (b[1] - a[1]) / 3.0], |w| [b[0] - w[0] * third, b[1] - w[1] * third]);
        d += &format!("C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", c[0], c[1], e[0], e[1], b[0], b[1]);
    }
    d
}

fn made(a: &Get, n: usize) -> Result<String, String> {
    let given = |k: &str| a.get(k).map(|v| v.trim());
    let text = given("text").filter(|v| !v.is_empty()).ok_or(format!("needs text, the words the line writes: {LIKE}"))?;
    let text = text.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'");
    let number = |k: &str, usual: f64| given(k).map_or(Ok(usual), |v| v.trim_end_matches("px").parse::<f64>().map_err(|_| format!("{k}=\"{v}\" is not a number. Move or grow the words with a <g> around them: {LIKE}")));
    let hand = given("hand").map_or(Ok(0), |h| HANDS.iter().position(|k| *k == h).ok_or(format!("hand=\"{h}\" is not known. There are script (one flowing thread) and plain (round single letters)")))?;
    let (all, _) = strokes(&text, hand)?;
    let ends = all.iter().flatten().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[0]), h.max(p[0])));
    let mut size = number("size", 200.0)?;
    if size <= 0.0 {
        return Err(format!("size=\"{size}\" must be above 0"));
    }
    if let Some(most) = given("width") {
        let most = most.trim_end_matches("px").parse::<f64>().ok().filter(|v| *v > 0.0).ok_or(format!("width=\"{most}\" is how wide the words may be, a number"))?;
        let own = (ends.1 - ends.0) * size / 1000.0;
        if own > most || given("size").is_none() {
            size *= most / own.max(1e-6);
        }
    }
    let k = size / 1000.0;
    let lead = match given("text-anchor").unwrap_or("start") {
        "start" => 0.0,
        "middle" => -(ends.0 + ends.1) / 2.0 * k,
        "end" => -ends.1 * k,
        v => return Err(format!("text-anchor=\"{v}\": write start, middle or end")),
    };
    let (x, y) = (number("x", 0.0)? + lead, number("y", 0.0)?);
    let mut all: Vec<Vec<P>> = all.iter().map(|s| s.iter().map(|p| [x + p[0] * k, y - p[1] * k]).collect()).collect();
    if let Some(v) = given("from") {
        let n: Vec<f64> = v.split([' ', ',']).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
        let [fx, fy] = n[..] else { return Err(format!("from=\"{v}\" is the point the line comes from, two numbers in the units of the drawing: from=\"540 900\"")) };
        let to = all.first().and_then(|s| s.first()).copied().unwrap_or([x, y]);
        let (c, e) = ([fx, fy + (to[1] - fy) * 0.75], [to[0] - size * 0.35, to[1] - (to[1] - fy) * 0.1]);
        let run: Vec<P> = (0..24).map(|i| {
            let t = i as f64 / 24.0;
            let w = [(1.0 - t).powi(3), 3.0 * t * (1.0 - t).powi(2), 3.0 * t * t * (1.0 - t), t.powi(3)];
            [0, 1].map(|j| w[0] * [fx, fy][j] + w[1] * c[j] + w[2] * e[j] + w[3] * to[j])
        }).collect();
        all.first_mut().into_iter().for_each(|s| { s.splice(0..0, run.iter().copied()); });
    }
    let d: String = all.iter().map(|s| smooth(s)).collect();
    let long: f64 = all.iter().map(|s| s.windows(2).map(|w| far(w[0], w[1])).sum::<f64>()).sum();
    let time = given("time").map_or(Ok((long / size / 9.0).clamp(0.6, 3.0)), |v| crate::style::seconds(v).map_err(|m| format!("time: {m}")))?;
    let style = given("style").unwrap_or("").trim_end_matches(';').to_string();
    let draws = if style.contains("animation") || time <= 0.0 { String::new() } else { format!("animation: draw {time:.3}s {} both", given("ease").unwrap_or("linear")) };
    let said = text.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    let mut out = format!("<path d=\"{d}\" data-pf-says=\"{said}\" data-pf-size=\"{size:.2}\" fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\"");
    if given("id").is_none() {
        out += &format!(" id=\"write-{n}\"");
    }
    if given("stroke-width").is_none() && !style.contains("stroke-width") {
        out += &format!(" stroke-width=\"{:.2}\"", size * 0.055);
    }
    let all = [style, draws].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ");
    if !all.is_empty() {
        out += &format!(" style=\"{all}\"");
    }
    let mut more: Vec<_> = a.iter().filter(|(k, _)| **k == "at" || **k != "style" && !OWN.split(' ').any(|o| o == **k)).collect();
    more.sort();
    more.iter().for_each(|(k, v)| out += &format!(" {k}=\"{v}\""));
    Ok(out + "></path>")
}

pub fn expand(src: &str, bad: &mut Vec<(String, String)>) -> String {
    let mut out = String::with_capacity(src.len());
    let (mut rest, mut n) = (src, 0);
    while let Some(i) = rest.find("<write") {
        let Some(end) = tag_end(&rest[i..]).map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        if !rest[i + 6..].starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>') {
            out.push_str(&rest[i..=end]);
            rest = &rest[end + 1..];
            continue;
        }
        n += 1;
        let made = if out.matches("<svg").count() > out.matches("</svg").count() { made(&attrs(rest[i + 6..end].trim_end_matches('/')), n) } else { Err(format!("belongs in a drawing: {LIKE}")) };
        match made {
            Ok(x) => out += &x,
            Err(m) => bad.push(("<write>".into(), m)),
        }
        rest = &rest[end + 1..];
        if let Some(c) = rest.find("</write>").filter(|c| rest[..*c].trim().is_empty()) {
            rest = &rest[c + 8..];
        }
    }
    led(out + rest)
}

fn led(src: String) -> String {
    let mut out = src.clone();
    for part in src.split("<path d=").skip(1).filter(|p| p.contains("data-pf-says=")) {
        let Some(end) = tag_end(part) else { continue };
        let line = format!("<path d={}", &part[..end]);
        let a = attrs(&line[5..]);
        let Some(id) = a.get("id") else { continue };
        let pace = a.get("style").and_then(|s| s.split("draw ").nth(1)).and_then(|s| s.split_once(' ')).map(|(t, e)| (t.to_string(), e.trim_end_matches(" both").to_string()));
        let Some((time, ease)) = pace else { continue };
        for mark in [format!("path=\"#{id}\""), format!("path='#{id}'")] {
            let mut from = 0;
            while let Some(i) = out[from..].find(&mark).map(|i| from + i) {
                from = i + mark.len();
                let (Some(open), Some(close)) = (out[..i].rfind('<'), tag_end(&out[i..]).map(|e| i + e)) else { continue };
                let own = attrs(&out[open + 1..close]);
                if out[open..].starts_with("<text") || ["time", "stops", "rest", "ease", "loop"].iter().any(|k| own.contains_key(k)) {
                    continue;
                }
                let at = a.get("at").filter(|_| !own.contains_key("at")).map_or(String::new(), |v| format!(" at=\"{v}\""));
                out.insert_str(from, &format!(" time=\"{time}\" ease=\"{ease}\"{at}"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_in_script_is_one_line_from_left_to_right_and_its_dots_come_last() {
        let (all, wide) = strokes("aniline", 0).unwrap();
        assert_eq!(all.len(), 3, "the word and two dots");
        assert!(all[0].len() > 80 && all[0].last().unwrap()[0] > wide * 0.9 && all[0][0][0] < wide * 0.2);
        assert!(all[1][0][0] < all[2][0][0]);
        assert!(strokes("Ünïcødé & 24,50 €!", 1).is_ok() || strokes("Ünïcødé & 24!", 1).is_ok());
        assert!(strokes("你好", 0).unwrap_err().contains("\"你\""));
    }

    #[test]
    fn a_smooth_line_goes_through_every_point_and_keeps_its_corners() {
        let d = smooth(&[[0.0, 0.0], [10.0, 0.0], [20.0, 3.0], [20.0, 30.0]]);
        assert!(d.starts_with("M0.0 0.0C") && d.contains(" 10.0 0.0C") && d.contains(" 20.0 3.0C20.0 12.0 20.0 21.0 20.0 30.0"), "{d}");
    }
}
