use crate::voice::{piece, store};
use std::{fs, path::{Path, PathBuf}};

const PH: &str = "https://dl.polyhaven.org/file/ph-assets/HDRIs/extra/Tonemapped%20JPG";
const HAVEN: &str = "CC0 1.0, public domain (polyhaven.com/license): no credit needed";
const PUBLIC: &str = "NASA imagery, generally not subject to copyright in the United States (nasa.gov/nasa-brand-center/images-and-media): name NASA as the source and do not suggest that NASA endorses the film";

#[derive(PartialEq)]
pub struct Picture {
    pub name: &'static str,
    pub planet: bool,
    note: &'static str,
    page: &'static str,
    url: &'static str,
    size: u64,
    sum: &'static str,
    by: &'static str,
}

const SHELF: [Picture; 15] = [
    Picture { name: "partly-cloudy", planet: false, note: "blue midday sky with white clouds, sun high; sky only", page: "https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky", url: "kloofendal_48d_partly_cloudy_puresky", size: 22162150, sum: "2bdd7abe32f1d2f7a626e0a6e45bb808313f29bd41d758eacbdba91560e93f04", by: "Greg Zaal and Jarod Guest" },
    Picture { name: "clear-noon", planet: false, note: "clear blue sky, high sun; sky only", page: "https://polyhaven.com/a/kloofendal_43d_clear_puresky", url: "kloofendal_43d_clear_puresky", size: 17733930, sum: "56e855ee178284a83923de8cbf6c1b71d25d0b51810ced72873b44c9c7db77cc", by: "Greg Zaal" },
    Picture { name: "dusk", planet: false, note: "soft violet and pink dusk; sky only", page: "https://polyhaven.com/a/qwantani_dusk_2_puresky", url: "qwantani_dusk_2_puresky", size: 23268379, sum: "9c2936a301fbc1b700a2ef3d8fdb50644df0e3c2bf2c5329527bb3685d55b32a", by: "Greg Zaal and Jarod Guest" },
    Picture { name: "sunset", planet: false, note: "orange sunset behind broken clouds; sky only", page: "https://polyhaven.com/a/belfast_sunset_puresky", url: "belfast_sunset_puresky", size: 16150434, sum: "a774a5144689e9cd721d6fb34638a29ef9814ff3b7048dcba23a2fee26aefdf4", by: "Dimitrios Savva, Greg Zaal and Jarod Guest" },
    Picture { name: "night", planet: false, note: "starry night with the milky way and lights on the horizon", page: "https://polyhaven.com/a/qwantani_night_puresky", url: "qwantani_night_puresky", size: 30309210, sum: "e557a79662a413d93e7248a418a1f2f11cca604ffd3a56bb9687d925629b7e2d", by: "Greg Zaal and Jarod Guest" },
    Picture { name: "snowfield", planet: false, note: "landscape: snow with tracks, bare trees, low sun", page: "https://polyhaven.com/a/snowy_field", url: "snowy_field", size: 4465689, sum: "871a8e2bc6a3e7be1170e4217ea539704287d6acb0834a58d7c1ba2fcb5032a2", by: "Andreas Mischok" },
    Picture { name: "dawn-hills", planet: false, note: "landscape: rocky hills under a pink dawn", page: "https://polyhaven.com/a/kiara_1_dawn", url: "kiara_1_dawn", size: 5694761, sum: "57b73d1e8e36c2d1e41cc2a0f8e790d57c8ce391fdd808601b160e2c53160226", by: "Greg Zaal" },
    Picture { name: "mountain-view", planet: false, note: "landscape: green field, forest and a table mountain", page: "https://polyhaven.com/a/lilienstein", url: "lilienstein", size: 9820679, sum: "da52935f27e8430db6a56d61e7b40f99560f2b71d3e82231f7780494cf8a6983", by: "Andreas Mischok" },
    Picture { name: "desert", planet: false, note: "landscape: sand and rocks under a deep blue sky", page: "https://polyhaven.com/a/goegap", url: "goegap", size: 6050862, sum: "62919c5b11e78a52e0ce320b0d425bc44f9beb153bc6b0e561cc4115df60ddd1", by: "Greg Zaal" },
    Picture { name: "sunflowers", planet: false, note: "landscape: country road past a sunflower field, clouds", page: "https://polyhaven.com/a/sunflowers", url: "sunflowers", size: 7095284, sum: "f7a177cb7edf6c6b116586a677f82b03eb6324ebc8bc00f74e8139f86686d6a0", by: "Sergej Majboroda" },
    Picture { name: "beach-sunrise", planet: false, note: "landscape: sandy beach, sea and the rising sun", page: "https://polyhaven.com/a/umhlanga_sunrise", url: "umhlanga_sunrise", size: 5519579, sum: "eca284ee49844eadc13c594afbd34931516116a6434181de8496b86ec79f4a1f", by: "Greg Zaal" },
    Picture { name: "earth", planet: true, note: "the Earth without clouds, 2048 x 1024", page: "https://svs.gsfc.nasa.gov/2915", url: "https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a002900/a002915/bluemarble-2048.png", size: 1511379, sum: "ae6214b078ed0864c96f74bcb10ae3021f6eb116f8059797efe0fa9ea8b89d35", by: "NASA/GSFC, Blue Marble data courtesy of Reto Stockli" },
    Picture { name: "moon", planet: true, note: "the Moon, 2048 x 1024", page: "https://svs.gsfc.nasa.gov/4720", url: "https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a004700/a004720/lroc_color_2k.jpg", size: 457942, sum: "f7130a1822681fa7512d7dcfd40db8c10b9ba4f06777910348698260ed7a2170", by: "NASA's Scientific Visualization Studio, from Lunar Reconnaissance Orbiter data" },
    Picture { name: "mars", planet: true, note: "Mars, 1440 x 720", page: "https://github.com/nasa/NASA-3D-Resources", url: "https://raw.githubusercontent.com/nasa/NASA-3D-Resources/11ebb4ee043715aefbba6aeec8a61746fad67fa7/Images%20and%20Textures/Mars/Mars.jpg", size: 972896, sum: "12ec6bf02ebd42a246edc778cb2ce8c595b4d9f0892badf0bfff8abb2303c780", by: "NASA, from NASA 3D Resources" },
    Picture { name: "jupiter", planet: true, note: "Jupiter as Cassini saw it, 3601 x 1801", page: "https://science.nasa.gov/photojournal/cassinis-best-maps-of-jupiter-cylindrical-map/", url: "https://assets.science.nasa.gov/content/dam/science/psd/photojournal/pia/pia07/pia07782/PIA07782.jpg", size: 441285, sum: "6b835ddd8036ea9efd25def04f75aa60b69b096025a37eeae5e9b6978e0a2281", by: "NASA/JPL/Space Science Institute (PIA07782)" },
];

impl Picture {
    fn kind(&self) -> &'static str {
        if self.planet { "planet" } else { "sky" }
    }

    fn url(&self) -> String {
        if self.url.starts_with("https://") { self.url.into() } else { format!("{PH}/{}.jpg", self.url) }
    }

    fn file(&self) -> String {
        format!("{}-{}.{}", self.kind(), self.name, if self.url.ends_with(".png") { "png" } else { "jpg" })
    }

    fn terms(&self) -> &'static str {
        if self.planet { PUBLIC } else { HAVEN }
    }

    fn credit(&self) -> String {
        if self.planet {
            format!("Planet picture \"{}\": {}", self.name, self.by)
        } else {
            format!("Sky picture \"{}\": {}, Poly Haven, CC0 (no credit needed)", self.name, self.by)
        }
    }

    fn proof(&self) -> String {
        format!("{}\nBy: {}\nSource: {}\nFile: {}\nLicence: {}\nSHA-256: {}\n", self.name, self.by, self.page, self.url(), self.terms(), self.sum)
    }

    fn about(&self) -> String {
        let used = if self.planet { format!("<mesh shape=\"sphere\" size=\"2\" texture=\"planet:{}\"/>", self.name) } else { format!("<world background=\"sky:{}\">", self.name) };
        format!("{}: {}, {:.1} MB\n  {used}\n  by {}, {}", self.name, self.note, self.size as f64 / 1e6, self.by, self.page)
    }

    fn kept(&self) -> Result<PathBuf, String> {
        Ok(store()?.join("skies").join(self.file()))
    }

    fn bring(&self) -> Result<PathBuf, String> {
        let to = self.kept()?;
        piece(&to, &self.url(), self.size, self.sum).map_err(|why| format!("the {} \"{}\" could not be fetched ({why}). Run this where the network is open, for example during setup: `postyframes fetch {} {}`. It fills {}; set PF_STORE to use another folder, then and now", self.kind(), self.name, self.kind(), self.name, to.parent().unwrap_or(&to).display()))?;
        fs::write(to.with_extension("licence.txt"), self.proof()).map_err(|e| format!("can't write beside {}: {e}", to.display()))?;
        Ok(to)
    }
}

fn exact(planet: bool, name: &str) -> Option<&'static Picture> {
    SHELF.iter().find(|p| p.planet == planet && p.name == name)
}

fn names(planet: bool) -> String {
    SHELF.iter().filter(|p| p.planet == planet).map(|p| p.name).collect::<Vec<_>>().join(", ")
}

pub fn list() -> String {
    let part = |planet| SHELF.iter().filter(|p| p.planet == planet).map(Picture::about).collect::<Vec<_>>().join("\n");
    format!("Skies and landscapes all around a <world> (CC0, from Poly Haven). Fetch one once: `postyframes fetch sky dusk`. sky-turn=\"90\" turns it, in degrees, and takes a formula.\n{}\n\nPlanets (from NASA), for a sphere. Fetch: `postyframes fetch planet mars`.\n{}\n\n`check` and `render` print where each picture used comes from.", part(false), part(true))
}

pub fn fetch(planet: bool, asked: &[String], out: Option<&str>) -> Result<String, String> {
    let kind = if planet { "planet" } else { "sky" };
    if asked.is_empty() {
        return Err(format!("which {kind}? There are: {}. `postyframes things sky` tells what each shows", names(planet)));
    }
    let all: Vec<&Picture> = asked.iter().map(|a| exact(planet, a).ok_or_else(|| format!("there is no {kind} called \"{a}\". There are: {}", names(planet)))).collect::<Result<_, _>>()?;
    let mut said = String::new();
    for p in all {
        let mut place = p.bring()?;
        if let Some(dir) = out {
            fs::create_dir_all(dir).map_err(|e| format!("can't make {dir}: {e}"))?;
            let to = Path::new(dir).join(p.file());
            fs::copy(&place, &to).and_then(|_| fs::write(to.with_extension("licence.txt"), p.proof())).map_err(|e| format!("can't write {}: {e}", to.display()))?;
            place = to;
        }
        said += &format!("{}\n  licence: {}\n  it is in {}\n", p.about(), p.terms(), place.display());
    }
    Ok(said)
}

pub fn read(dir: &Path, planet: bool, name: &str) -> Result<Vec<u8>, String> {
    if name.ends_with(".jpg") || name.ends_with(".jpeg") || name.ends_with(".png") {
        return crate::film::fetch(dir, name);
    }
    let kind = if planet { "planet" } else { "sky" };
    let p = exact(planet, name).ok_or_else(|| format!("there is no {kind} called \"{name}\". There are: {}{}", names(planet), if planet { "" } else { ", or a 360 degree picture of your own, sky:pano.jpg" }))?;
    let beside = format!("assets/{}", p.file());
    if let Ok(b) = crate::film::fetch(dir, &beside) {
        return Ok(b);
    }
    match p.kept().ok().and_then(|at| fs::read(at).ok()).filter(|b| b.len() as u64 == p.size) {
        Some(b) => {
            crate::film::took(beside);
            Ok(b)
        }
        None => Err(format!("the {kind} \"{name}\" is not on this computer yet. Run: `postyframes fetch {kind} {name}`")),
    }
}

pub fn kept(name: &str) -> Option<PathBuf> {
    let file = name.strip_prefix("assets/")?;
    SHELF.iter().find(|p| p.file() == file)?.kept().ok().filter(|p| p.is_file())
}

pub fn owed(src: &str) -> Vec<String> {
    let page = scraper::Html::parse_fragment(src);
    let named: std::collections::BTreeSet<&str> = page.tree.values().filter_map(|n| n.as_element()).flat_map(|e| e.attrs().filter(|a| a.0 == "background" || a.0 == "texture").map(|a| a.1.trim())).collect();
    SHELF.iter().filter(|p| named.contains(format!("{}:{}", p.kind(), p.name).as_str())).map(Picture::credit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_has_its_source_licence_checksum_and_credit() {
        for p in &SHELF {
            assert!(p.url().starts_with("https://") && p.page.starts_with("https://") && !p.by.is_empty() && p.size > 100_000, "{}", p.name);
            assert!(p.sum.len() == 64 && p.sum.bytes().all(|b| b.is_ascii_hexdigit()), "{}", p.name);
            assert!(p.proof().contains(p.page) && p.proof().contains(p.terms()), "{}", p.name);
            let host = if p.planet { p.url().contains("nasa") } else { p.url().contains("dl.polyhaven.org") };
            assert!(host, "{}", p.url());
        }
        assert_eq!(SHELF.iter().map(Picture::file).collect::<std::collections::BTreeSet<_>>().len(), SHELF.len());
    }

    #[test]
    fn a_film_owes_each_picture_it_names_once() {
        let film = r#"<film><scene><world background=sky:dusk><mesh shape="sphere" texture = ' planet:mars '/><mood background="sky:dusk"></mood></world><p>texture="planet:moon" in words</p></scene></film>"#;
        let owed = owed(film);
        assert_eq!(owed.len(), 2);
        assert!(owed[0].contains("Poly Haven") && owed[1].contains("NASA"), "{owed:?}");
    }
}
