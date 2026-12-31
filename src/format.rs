pub fn needs(asked: &str) -> Result<(), String> {
    enough(asked, env!("CARGO_PKG_VERSION"))
}

fn parts(v: &str) -> Option<Vec<u32>> {
    let all: Vec<u32> = v.trim().split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
    (1..=3).contains(&all.len()).then_some(all)
}

fn enough(asked: &str, here: &str) -> Result<(), String> {
    let want = parts(asked).ok_or(format!("<film needs=\"{asked}\">: needs is the oldest version of PostyFrames that can play the film, like needs=\"1.0\""))?;
    let own = parts(here).unwrap_or_default();
    if own < want {
        return Err(format!("this film needs PostyFrames {} and this is {here}. Get the newest: github.com/xhusnain/postyframes#install", asked.trim()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::enough;
    use std::collections::BTreeMap;

    fn words() -> BTreeMap<String, Vec<String>> {
        let mut all = crate::silent::format();
        for tag in ["world", "moves", "mood", "group", "thing", "light", "shot", "morph", "coat", "press", "pour", "skin", "steam", "mesh", "model", "text", "flame", "particles"] {
            all.insert(format!("3d {tag}"), crate::known::names(tag).into_iter().map(String::from).collect());
        }
        let list = |v: &[&str]| v.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        all.insert("parts".into(), list(&crate::parts::NAMES));
        all.insert("looks around a person".into(), crate::around::looks());
        all.insert("animations".into(), list(&crate::css::BUILT_IN_NAMES));
        all.insert("feels".into(), list(&crate::style::FEELS));
        all.insert("marks".into(), list(&crate::marks::LOOKS));
        all.insert("scenery".into(), list(&crate::scenery::SHAPES));
        all.insert("things".into(), crate::things::all().iter().map(|t| t.0.to_string()).collect());
        all.insert("sets".into(), crate::sets::all().iter().map(|s| s.name.to_string()).collect());
        all.values_mut().for_each(|v| {
            v.sort();
            v.dedup();
        });
        all
    }

    #[test]
    fn every_word_of_the_format_of_1_0_is_still_known() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/format-1/words.txt");
        let now = words();
        if std::env::var_os("PF_FREEZE").is_some() {
            std::fs::write(&file, now.iter().map(|(k, v)| format!("{k}: {}\n", v.join(" "))).collect::<String>()).unwrap();
        }
        let text = std::fs::read_to_string(file).unwrap();
        assert!(text.lines().count() > 60);
        for line in text.lines() {
            let (tag, old) = line.split_once(": ").unwrap();
            let gone: Vec<&str> = old.split_whitespace().filter(|w| !now.get(tag).is_some_and(|v| v.iter().any(|x| x == w))).collect();
            assert!(gone.is_empty(), "films made with 1.0 may use {gone:?} ({tag}), and every 1.x has to know them");
        }
    }

    #[test]
    fn a_film_says_which_version_it_needs() {
        for (asked, here, fine) in [("1.0", "1.0.0", true), ("1", "1.4.2", true), ("1.4.2", "1.4.2", true), ("1.5", "1.4.2", false), ("2", "1.9.0", false), ("1.10", "1.9.0", false)] {
            assert_eq!(enough(asked, here).is_ok(), fine, "{asked} {here}");
        }
        assert!(enough("new", "1.0.0").unwrap_err().contains("needs=\"1.0\""));
        assert!(enough("1.5", "1.4.2").unwrap_err().contains("needs PostyFrames 1.5 and this is 1.4.2"));
    }
}
