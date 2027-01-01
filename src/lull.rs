use crate::{film::{Film, Problem}, memo};

const SHORT: (f64, f64) = (0.37, 1.05);
const BLACK: [f64; 2] = [9.0, 40.0];
const LIT: f64 = 16.0;

fn named(key: u64) -> u64 {
    crate::film::hash(format!("light {key}").as_bytes())
}

pub fn keep(key: u64, px: &[u8]) {
    let mut many = [0usize; 256];
    px.as_chunks::<4>().0.iter().for_each(|p| many[(p[0] as usize * 54 + p[1] as usize * 183 + p[2] as usize * 19) >> 8] += 1);
    let all = (px.len() / 4).max(1);
    let mean = many.iter().enumerate().map(|(v, n)| v * n).sum::<usize>() as f64 / all as f64;
    let mut seen = 0;
    let top = many.iter().rposition(|n| { seen += n; seen * 50 >= all }).unwrap_or(0);
    memo::put(named(key), &[mean, top as f64]);
}

pub fn dark(film: &Film, at: &[f64], key: impl Fn(f64) -> u64) -> Vec<Problem> {
    let light: Vec<Option<[f64; 2]>> = at.iter().map(|t| memo::get(named(key(*t))).and_then(|v| Some([*v.first()?, *v.get(1)?]))).collect();
    spans(&light).into_iter().take(3).map(|(a, b)| {
        let text = format!("the picture is almost black around {}: between two bright pictures that looks like a fault, not like darkness. Let the light of the next place be seen before the last one is gone: a lamp behind the door, the first thing already lit, or a shorter way through", if a == b { format!("{:.1} s", at[a]) } else { format!("{:.1} to {:.1} s", at[a], at[b]) });
        let place = film.scenes.iter().rfind(|s| s.start <= at[a] + 0.01).map_or(String::new(), |s| s.id.clone());
        Problem { error: false, code: "black-gap", text, place, time: Some((at[a], at[b])) }
    }).collect()
}

fn spans(light: &[Option<[f64; 2]>]) -> Vec<(usize, usize)> {
    let black = |i: usize| light[i].is_some_and(|l| l[0] < BLACK[0] && l[1] < BLACK[1]);
    let mut out: Vec<(usize, usize)> = vec![];
    for i in (0..light.len()).filter(|i| black(*i)) {
        match out.last_mut() {
            Some(s) if s.1 + 1 == i => s.1 = i,
            _ => out.push((i, i)),
        }
    }
    let lit = |i: Option<usize>| i.and_then(|i| light.get(i).copied().flatten()).is_some_and(|l| l[0] > LIT || l[1] > 2.0 * BLACK[1]);
    out.retain(|s| s.1 - s.0 < 4 && lit(s.0.checked_sub(1)) && lit(Some(s.1 + 1)));
    out
}

pub fn wordless(film: &Film, worded: &[(f64, bool)]) -> Vec<Problem> {
    if !(3.0..=15.0).contains(&film.dur) || film.cues.iter().any(|c| c.speech) {
        return vec![];
    }
    let gaps = gaps(worded);
    let Some(first) = gaps.first() else { return vec![] };
    let when = gaps.iter().take(4).map(|g| format!("{:.1} to {:.1} s", g.0, g.1)).collect::<Vec<_>>().join(", ");
    let text = format!("no words are on screen from {when}: so short a gap between two lines looks as if one were missing. Let the next line come while the last one leaves, or keep the last one until then");
    let place = film.scenes.iter().rfind(|s| s.start <= first.0 + 0.01).map_or(String::new(), |s| s.id.clone());
    vec![Problem { error: false, code: "word-gap", text, place, time: Some(*first) }]
}

fn gaps(all: &[(f64, bool)]) -> Vec<(f64, f64)> {
    let on: Vec<usize> = (0..all.len()).filter(|i| all[*i].1).collect();
    on.windows(2).map(|w| (all[w[0]].0, all[w[1]].0)).filter(|g| (SHORT.0..SHORT.1).contains(&(g.1 - g.0))).map(|g| (g.0 + 0.1, g.1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_gap_between_two_lines_counts_and_a_long_rest_does_not() {
        let film = |off: &[(f64, f64)]| (0..300).map(|i| i as f64 / 30.0).map(|t| (t, t < 9.0 && !off.iter().any(|o| t >= o.0 && t < o.1))).collect::<Vec<_>>();
        assert_eq!(gaps(&film(&[(3.0, 3.5)])).len(), 1);
        assert!(gaps(&film(&[(3.0, 3.1), (4.0, 7.0), (0.0, 0.8)])).is_empty());
    }

    #[test]
    fn a_black_moment_counts_between_bright_pictures_only() {
        let (day, night) = (Some([90.0, 220.0]), Some([2.0, 6.0]));
        assert_eq!(spans(&[day, day, night, night, day]), [(2, 3)]);
        assert!(spans(&[night, night, day, day, night, night]).is_empty());
        assert!(spans(&[day, None, night, day]).is_empty());
        assert!(spans(&[day, night, night, night, night, night, day]).is_empty());
    }
}
