//! Makes the units' puppets, and shows them while one works on them.
//!
//!     cargo run -p cc_puppet --features tool -- bake
//!     cargo run -p cc_puppet --features tool -- ruler nuisance -o /tmp/ruler.png
//!     cargo run -p cc_puppet --features tool -- strip nuisance hisser -o /tmp/strip.png
//!
//! A rig is a file `assets/puppets/<sheet>/<name>.ron`; its folder says on which
//! sheet the pieces go. A picture `people/*` in it stands for a whole folder. `bake` writes `assets/sprites/puppets/<sheet>.png` and
//! `assets/puppets/puppets.bin`. `ruler` shows a picture eight times as large
//! with a grid in its own pixels, the joints and the outlines. `strip` paints a
//! row per figure: standing, a round of steps, a blow, a hit, a fall; with
//! `TRICKS=1` before it: braced, sitting, asleep, stunned; with `WALK=1`: a whole
//! round of steps in twenty-four pictures, down a `SLOPE` of the screen.
//! Options: `-o FILE`, `-z ZOOM` (3: three times game size).

use std::path::{Path, PathBuf};

use cc_puppet::bake::{self, Picture};
use cc_puppet::motion::{Moment, pose};
use cc_puppet::paint;
use cc_puppet::puppet::{self, Cast, Sheet, TO_THE_LEFT};
use cc_puppet::rig::{How, Rig};
use glam::{Vec2, vec2};

const RIGS: &str = "assets/puppets";
const SHEETS: &str = "assets/sprites/puppets";
const GRASS: [u8; 4] = [122, 152, 90, 255];

fn main() {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let mut option = |name: &str| {
        let at = words.iter().position(|w| w == name)?;
        words.remove(at);
        (at < words.len()).then(|| words.remove(at))
    };
    let out = PathBuf::from(option("-o").unwrap_or_else(|| "/tmp/puppets.png".into()));
    let zoom: f32 = option("-z").and_then(|z| z.parse().ok()).unwrap_or(3.0);
    let done = match words.first().map(String::as_str) {
        Some("bake") => bake_all(),
        Some("ruler") if words.len() > 1 => ruler(&words[1..], &out),
        Some("strip") if words.len() > 1 => strip(&words[1..], &out, zoom),
        _ => Err("puppets bake | ruler NAME.. | strip NAME..  [-o FILE] [-z ZOOM]".into()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

/// A rig, and where its picture is.
struct Figure {
    /// Its file, without the folder and the ending.
    name: String,
    rig: Rig,
    picture: PathBuf,
    /// Its pieces, if they were painted apart.
    drawn: Option<PathBuf>,
}

/// The files of a folder in an order that stays.
fn list(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let found = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = found.filter_map(|f| Some(f.ok()?.path())).collect();
    paths.sort();
    Ok(paths)
}

/// Every sheet with its figures.
fn sheets() -> Result<Vec<(String, Vec<Figure>)>, String> {
    let dirs = list(Path::new(RIGS))?.into_iter().filter(|p| p.is_dir());
    dirs.map(|dir| Ok((dir.file_name().unwrap().to_string_lossy().into_owned(), figures(&dir)?))).collect()
}

/// A rig whose picture ends with a star serves every picture of that name
/// which has none of its own; the longer name wins.
fn figures(dir: &Path) -> Result<Vec<Figure>, String> {
    let mut found: Vec<(usize, Figure)> = Vec::new();
    for path in list(dir)?.into_iter().filter(|p| p.extension().is_some_and(|e| e == "ron")) {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let rig: Rig = ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let apart = rig.joints.iter().any(|j| j.how == How::Drawn);
        let drawn = apart.then(|| path.with_extension("png"));
        let Some(start) = rig.picture.strip_suffix('*') else {
            let with = |end: &str| PathBuf::from(format!("assets/sprites/{}{end}.png", rig.picture));
            let picture = Some(with("_idle")).filter(|p| p.exists()).unwrap_or_else(|| with(""));
            found.push((usize::MAX, Figure { name, rig, picture, drawn }));
            continue;
        };
        let (folder, start) = start.rsplit_once('/').unwrap_or(("", start));
        for picture in list(&Path::new("assets/sprites").join(folder))? {
            let name = picture.file_stem().unwrap().to_string_lossy().into_owned();
            if name.starts_with(start) && picture.extension().is_some_and(|e| e == "png") {
                let rig = Rig { picture: format!("{folder}/{name}"), ..rig.clone() };
                found.push((start.len(), Figure { name, rig, picture, drawn: drawn.clone() }));
            }
        }
    }
    found.sort_by(|a, b| a.1.name.cmp(&b.1.name).then(b.0.cmp(&a.0)));
    found.dedup_by(|later, first| later.1.rig.picture == first.1.rig.picture);
    Ok(found.into_iter().map(|f| f.1).collect())
}

fn read(figure: &Figure) -> Result<(Picture, Option<Picture>), String> {
    Ok((paint::load(&figure.picture)?, figure.drawn.as_deref().map(paint::load).transpose()?))
}

fn find(name: &str) -> Result<Figure, String> {
    let mut figures = sheets()?.into_iter().flat_map(|(_, figures)| figures);
    figures.find(|f| f.name == name).ok_or_else(|| format!("no {RIGS}/*/{name}.ron"))
}

fn bake_all() -> Result<(), String> {
    let mut all = Cast::default();
    std::fs::create_dir_all(SHEETS).map_err(|e| e.to_string())?;
    for (number, (name, figures)) in sheets()?.into_iter().enumerate() {
        let mut cuts = Vec::new();
        for figure in &figures {
            let (picture, drawn) = read(figure)?;
            let Rig { words, looks_left, .. } = &figure.rig;
            let turned = picture.with_words_turned(words);
            let (to_the_right, to_the_left) = if *looks_left { (turned, picture) } else { (picture, turned) };
            cuts.push(bake::cut(&figure.rig, &to_the_right, drawn.as_ref(), number as u8));
            if !words.is_empty() {
                let rig = Rig { picture: format!("{}{TO_THE_LEFT}", figure.rig.picture), ..figure.rig.clone() };
                cuts.push(bake::cut(&rig, &to_the_left, drawn.as_ref(), number as u8));
            }
        }
        let (sheet, puppets) = bake::pack(cuts, 1024);
        let corners: usize = puppets.iter().map(|p| p.corners.len()).sum();
        println!("{name}: {} figures, {} by {}, {} corners each", puppets.len(), sheet.w, sheet.h, corners / puppets.len().max(1));
        paint::save(&PathBuf::from(format!("{SHEETS}/{name}.png")), &sheet)?;
        all.sheets.push(Sheet { name, size: vec2(sheet.w as f32, sheet.h as f32) });
        all.puppets.extend(puppets);
    }
    let file = format!("{RIGS}/puppets.bin");
    let bytes = puppet::write(&all);
    println!("{file}: {} figures, {} kB", all.puppets.len(), bytes.len() / 1024);
    std::fs::write(&file, bytes).map_err(|e| format!("{file}: {e}"))
}

fn ruler(names: &[String], out: &Path) -> Result<(), String> {
    const K: usize = 8;
    let side = 128 * K;
    let mut canvas = Picture { w: side * names.len(), h: side, px: vec![GRASS; side * names.len() * side] };
    for (n, name) in names.iter().enumerate() {
        // A name without a rig is a picture somebody is about to make one for.
        let (rig, picture) = match find(name).and_then(|f| Ok((read(&f)?.0, f.rig))) {
            Ok((picture, rig)) => (Some(rig), picture),
            Err(e) if e.starts_with("no ") => {
                let found = ["units", "heroes", "looks"].map(|d| PathBuf::from(format!("assets/sprites/{d}/{name}_idle.png")));
                let path = found.iter().find(|p| p.exists()).ok_or(e)?;
                (None, paint::load(path)?)
            }
            Err(e) => return Err(e),
        };
        let x0 = n * side;
        for (y, x) in (0..side).flat_map(|y| (0..side).map(move |x| (y, x))) {
            let c = picture.at(x / K, y / K);
            if c[3] > 0 {
                let (a, i) = (f32::from(c[3]) / 255.0, y * canvas.w + x0 + x);
                let under = canvas.px[i];
                canvas.px[i] = std::array::from_fn(|k| (f32::from(under[k]) * (1.0 - a) + f32::from(c[k]) * a) as u8);
                canvas.px[i][3] = 255;
            }
        }
        let place = |x: f32, y: f32| vec2(x0 as f32 + x * K as f32, y * K as f32);
        for t in (0..=12).map(|t| t * 10) {
            let color = if t % 50 == 0 { [255.0, 255.0, 0.0, 0.5] } else { [255.0, 255.0, 255.0, 0.22] };
            paint::stroke(&mut canvas, place(t as f32, 0.0), place(t as f32, 127.9), color);
            paint::stroke(&mut canvas, place(0.0, t as f32), place(127.9, t as f32), color);
            paint::number(&mut canvas, t, x0 + t * K + 3, 3, 3);
            paint::number(&mut canvas, t, x0 + 3, t * K + 3, 3);
        }
        for joint in rig.iter().flat_map(|r| &r.joints) {
            let color = match joint.how {
                How::Cut | How::Drawn => [255.0, 60.0, 60.0, 1.0],
                How::Bend => [60.0, 220.0, 255.0, 1.0],
            };
            let o = &joint.outline;
            for i in 0..o.len() {
                let (a, b) = (o[i], o[(i + 1) % o.len()]);
                for d in [0.0, 0.15] {
                    paint::stroke(&mut canvas, place(a.0 + d, a.1 + d), place(b.0 + d, b.1 + d), color);
                }
            }
            for ends in joint.along.windows(2) {
                for d in [0.0, 0.15, 0.3] {
                    paint::stroke(&mut canvas, place(ends[0].0 + d, ends[0].1), place(ends[1].0 + d, ends[1].1), [255.0, 255.0, 80.0, 1.0]);
                }
            }
            let hip = joint.along[0];
            paint::ellipse(&mut canvas, place(hip.0, hip.1), Vec2::splat(6.0), [255.0, 255.0, 0.0, 1.0]);
        }
    }
    paint::save(out, &canvas)?;
    println!("{}", out.display());
    Ok(())
}

/// What a strip shows, from left to right.
fn moments() -> Vec<Moment> {
    let mut all = Vec::new();
    for clock in [0.4, 1.0, 1.9, 2.5] {
        all.push(Moment { clock, ..Default::default() });
    }
    for i in 0..8 {
        all.push(Moment { clock: 9.0 + i as f32 * 0.07, stride: i as f32 / 8.0, walk: 1.0, ..Default::default() });
    }
    for b in [-0.6, -0.1, 0.06, 0.2, 0.45, 0.75] {
        all.push(Moment { clock: 9.0, blow: Some(b), ..Default::default() });
    }
    if std::env::var_os("WALK").is_some() {
        let slope = std::env::var("SLOPE").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        return (0..24).map(|i| Moment { clock: 9.0, stride: i as f32 / 24.0, walk: 1.0, slope, ..Default::default() }).collect();
    }
    if std::env::var_os("WORK").is_some() {
        all.truncate(4);
        all.extend((0..8).map(|i| Moment { clock: 20.0 + i as f32 * 0.13, work: 1.0, ..Default::default() }));
    }
    if std::env::var_os("TRICKS").is_some() {
        all.truncate(1);
        all.extend([0.45, 1.0].map(|low| Moment { clock: 9.0, low, ..Default::default() }));
        all.extend([0.0, 0.5, 1.5].map(|t| Moment { clock: 9.0 + t, low: 1.0, doze: 1.0, ..Default::default() }));
        all.extend((0..6).map(|i| Moment { clock: 9.0 + i as f32 * 0.2, reel: 1.0, ..Default::default() }));
        all.push(Moment { clock: 9.0, blow: Some(0.06), low: 1.0, ..Default::default() });
        return all;
    }
    for hit in [1.0, 0.6] {
        all.push(Moment { clock: 9.0, hit, ..Default::default() });
    }
    for fall in [0.15, 0.3, 0.45, 0.6, 1.0] {
        all.push(Moment { clock: 9.0, fall, ..Default::default() });
    }
    all
}

fn strip(names: &[String], out: &Path, zoom: f32) -> Result<(), String> {
    const FINE: usize = 3;
    let moments = moments();
    let mut figures = Vec::new();
    for name in names {
        let figure = find(name)?;
        let (rig, (picture, drawn)) = (&figure.rig, read(&figure)?);
        let (sheet, mut puppets) = bake::pack(vec![bake::cut(rig, &picture, drawn.as_ref(), 0)], 512);
        figures.push((sheet, puppets.remove(0)));
    }
    let tall = figures.iter().map(|(_, p)| (32.0 + 16.0 * p.heavy) * p.height / p.side);
    let cell = 46.0 * zoom;
    let row = tall.fold(50.0, f32::max) * 1.25 * zoom;
    // Two lines per figure: standing and walking, then the rest.
    let first = 12;
    let (w, h) = ((cell * first as f32 * 1.1) as usize, (row * 2.0) as usize * names.len());
    let mut canvas = Picture { w: w * FINE, h: h * FINE, px: vec![GRASS; w * h * FINE * FINE] };
    let mut bones = Vec::new();
    for (n, name) in names.iter().enumerate() {
        let (sheet, p) = &figures[n];
        let size = 32.0 + 16.0 * p.heavy;
        for (i, moment) in moments.iter().enumerate() {
            let (line, column) = (i / first, i % first);
            let at = vec2((column as f32 + 0.55) * cell * 1.1, (n * 2 + line) as f32 * row + row * 0.82) * FINE as f32;
            paint::ellipse(&mut canvas, at, vec2(size * 0.5, size * 0.22) * zoom * FINE as f32, [40.0, 50.0, 30.0, 0.35]);
            pose(p, moment, &mut bones);
            paint::puppet(&mut canvas, sheet, p, &bones, at, size * zoom * FINE as f32);
        }
        println!("{name}: {} corners, {} triangles", p.corners.len(), p.triangles.len());
    }
    paint::save(out, &paint::shrink(&canvas, FINE))?;
    println!("{}", out.display());
    Ok(())
}
