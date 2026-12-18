//! Fly & Float and Palma Realty. Raster pages for the game's own phone target.
//! VISE sends menu state. No game calls or file decoding on the render thread.
use crate::{phonescreen as screen, shop::market::OFFERS, shop_events::reply};
use fontdue::Font;
use std::sync::{
    Arc, LazyLock, Mutex, Once,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};
type Color = [u8; 4];
pub struct Frame {
    pub number: u64,
    pub rgba: Vec<Color>,
    pub regions: Vec<[u32; 4]>,
    pub icon: bool,
    token: u64,
}
static FRAME: Mutex<Option<Arc<Frame>>> = Mutex::new(None);
static ENABLED: AtomicBool = AtomicBool::new(false);
static COPIED: AtomicU64 = AtomicU64::new(0);
static PAGE: Mutex<Option<(Instant, String)>> = Mutex::new(None);
static WORKER: Once = Once::new();
pub fn found() -> bool {
    ENABLED.load(Ordering::Acquire)
}
pub fn current() -> Option<Arc<Frame>> {
    FRAME.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn copied(n: u64) {
    COPIED.store(n, Ordering::Release)
}
fn hide() {
    ENABLED.store(false, Ordering::Release);
    screen::want(false);
    FRAME.lock().unwrap_or_else(|e| e.into_inner()).take();
}
pub(crate) fn request(data: &str) {
    if data == "off" {
        let mut pending = PAGE.lock().unwrap_or_else(|e| e.into_inner());
        *pending = None;
        hide();
        return;
    }
    WORKER.call_once(|| {
        if let Err(e) = std::thread::Builder::new()
            .name("vice-phone".into())
            .spawn(worker)
        {
            tracing::error!("phone worker {e}")
        }
    });
    *PAGE.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), data.into()));
}
fn worker() {
    if let Err(e) = screen::install() {
        tracing::error!("phone display unavailable: {e}");
        reply("screenFailed".into());
        return;
    }
    let mut number = 0;
    let mut last = String::new();
    let mut ack = 0;
    let mut since = Instant::now();
    let mut warned = false;
    loop {
        std::thread::sleep(Duration::from_millis(if found() { 12 } else { 35 }));
        let data = {
            let mut p = PAGE.lock().unwrap_or_else(|e| e.into_inner());
            if p.as_ref()
                .is_some_and(|(at, _)| at.elapsed() > Duration::from_secs(2))
            {
                *p = None;
                hide();
            }
            let Some((_, data)) = p.as_ref() else {
                last.clear();
                continue;
            };
            data.clone()
        };
        if last != data || !found() {
            let Some((token, rgba)) = paint(&data) else {
                hide();
                continue;
            };
            let p = PAGE.lock().unwrap_or_else(|e| e.into_inner());
            if !p.as_ref().is_some_and(|(_, s)| s == &data) {
                continue;
            }
            number += 1;
            *FRAME.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(Frame {
                rgba,
                number,
                token,
                regions: vec![[0, 0, 512, 1024]],
                icon: false,
            }));
            last = data;
            since = Instant::now();
            warned = false;
            screen::want(true);
            ENABLED.store(true, Ordering::Release);
            tracing::info!(
                "phone page {} {}",
                number,
                last.split('|').nth(1).unwrap_or("")
            );
        }
        if ack != number && COPIED.load(Ordering::Acquire) == number {
            if let Some(f) = current().filter(|f| f.number == number) {
                reply(format!("screenReady|{}", f.token));
                ack = number;
            }
        } else if !warned && ack != number && since.elapsed() > Duration::from_millis(1500) {
            warned = true;
            tracing::warn!(
                "phone display: no copy for page {number}: {}",
                screen::seen()
            );
            reply("screenFailed".into());
        }
    }
}

const W: usize = 512;
const H: usize = 1024;
const HEADER: usize = 76;
const PHOTO_END: usize = HEADER + 288;
const PAPER: Color = [250, 249, 245, 255];
const INK: Color = [21, 34, 41, 255];
const MUTED: Color = [77, 89, 96, 255];
const RULE: Color = [217, 221, 218, 255];
const WHITE: Color = [255; 4];
static FONT: LazyLock<Font> = LazyLock::new(|| {
    Font::from_bytes(
        include_bytes!("../scripts/vice_market_assets/Montserrat-SemiBold.ttf") as &[u8],
        fontdue::FontSettings::default(),
    )
    .unwrap()
});
struct Canvas(Vec<Color>);
fn mix(dst: &mut Color, src: Color, alpha: u8) {
    for i in 0..3 {
        dst[i] =
            ((dst[i] as u32 * (255 - alpha as u32) + src[i] as u32 * alpha as u32) / 255) as u8;
    }
}
impl Canvas {
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: Color) {
        for j in y..(y + h).min(H) {
            self.0[j * W + x..j * W + (x + w).min(W)].fill(c)
        }
    }
    fn button(&mut self, x: usize, y: usize, w: usize, h: usize, c: Color) {
        const R: usize = 10;
        self.rect(x, y + R, w, h - 2 * R, c);
        for j in 0..R {
            for row in [y + j, y + h - 1 - j] {
                self.rect(x + R, row, w - 2 * R, 1, c);
                for i in 0..R {
                    let dist = (R as f32 - i as f32 - 0.5).hypot(R as f32 - j as f32 - 0.5);
                    let alpha = (255. * (R as f32 + 0.5 - dist).clamp(0., 1.)) as u8;
                    for col in [x + i, x + w - 1 - i] {
                        mix(&mut self.0[row * W + col], c, alpha);
                    }
                }
            }
        }
    }
    fn text(&mut self, x: i32, baseline: i32, s: &str, size: f32, max: f32, right: bool, c: Color) {
        let s = s.to_uppercase();
        let width: f32 = s
            .chars()
            .map(|ch| FONT.metrics(ch, size).advance_width)
            .sum();
        let scale = (max / width.max(1.)).min(1.);
        let mut left = x as f32 - if right { width * scale } else { 0. };
        for ch in s.chars() {
            let (m, pix) = FONT.rasterize(ch, size * scale);
            let l = left.round() as i32 + m.xmin;
            let top = baseline - m.ymin - m.height as i32;
            for i in 0..m.height {
                for j in 0..m.width {
                    let (u, v) = (l + j as i32, top + i as i32);
                    if u >= 0 && v >= 0 && u < W as i32 && v < H as i32 {
                        mix(
                            &mut self.0[v as usize * W + u as usize],
                            c,
                            pix[i * m.width + j],
                        )
                    }
                }
            }
            left += m.advance_width;
        }
    }
    fn photo(&mut self, id: &str) -> Option<()> {
        let bytes = photo(id)?;
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        let stride = match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            _ => return None,
        };
        for y in 0..288 {
            for x in 0..512 {
                // Keep the bottom notification strip in the Bayside source outside the viewport.
                let (u, v) = if id == "bayside" {
                    (32 + x * 7 / 8, y * 7 / 8)
                } else {
                    (x, y)
                };
                let i = (v * info.height as usize / 288 * info.width as usize
                    + u * info.width as usize / 512)
                    * stride;
                self.0[(y + HEADER) * W + x] = [buf[i], buf[i + 1], buf[i + 2], 255];
            }
        }
        Some(())
    }
}
fn price(p: u32) -> String {
    if p >= 1000000 {
        format!("${},{:03},{:03}", p / 1000000, p / 1000 % 1000, p % 1000)
    } else if p >= 1000 {
        format!("${},{:03}", p / 1000, p % 1000)
    } else {
        format!("${p}")
    }
}
fn paint(data: &str) -> Option<(u64, Vec<Color>)> {
    let fields: Vec<_> = data.split('|').collect();
    let [
        token,
        id,
        view,
        choice,
        photo_index,
        owned,
        note,
        desc,
        action,
    ] = fields.as_slice()
    else {
        return None;
    };
    let token = token.parse::<u64>().ok()?;
    let o = OFFERS.iter().find(|o| o.id == *id)?;
    let wake = matches!(o.kind, "Boat" | "Plane");
    let (name, dark) = if wake {
        ("Fly & Float", [7, 64, 105, 255])
    } else {
        ("Palma Realty", [132, 38, 63, 255])
    };
    let mut b = Canvas(vec![PAPER; W * H]);
    b.rect(0, 0, W, HEADER, dark);
    b.text(26, 51, name, 36., 326., false, WHITE);
    b.text(486, 46, "VICE CITY", 19., 126., true, WHITE);
    let gallery = o.kind == "Home" && *view == "detail";
    if gallery && *photo_index == "2" {
        b.photo(&format!("{}-inside", o.id))?;
    } else {
        b.photo(o.id)?;
    }
    if gallery {
        b.rect(332, PHOTO_END - 54, 166, 42, dark);
        b.text(
            485,
            PHOTO_END as i32 - 25,
            if *photo_index == "2" {
                "Interior   2/2"
            } else {
                "Exterior   1/2"
            },
            18.,
            144.,
            true,
            WHITE,
        );
    }
    let tabs: &[(&str, &str)] = if wake {
        &[("Boat", "Boats"), ("Plane", "Planes")]
    } else {
        &[
            ("Home", "Homes"),
            ("Hangar", "Hangar"),
            ("Business", "Business"),
        ]
    };
    let step = 492 / tabs.len();
    let tab_size = 24.;
    let cap = FONT.metrics('H', tab_size);
    let baseline = PHOTO_END as i32 + 38 + cap.height as i32 / 2 + cap.ymin;
    for (i, (kind, label)) in tabs.iter().enumerate() {
        let x = 10 + i * step;
        let width: f32 = label
            .to_uppercase()
            .chars()
            .map(|ch| FONT.metrics(ch, tab_size).advance_width)
            .sum();
        let active = o.kind == *kind;
        b.text(
            (x + (step.saturating_sub(width.round() as usize)) / 2) as i32,
            baseline,
            label,
            tab_size,
            step as f32,
            false,
            if active { dark } else { MUTED },
        );
        if active {
            b.rect(x + 12, PHOTO_END + 71, step - 24, 5, dark)
        }
    }
    if *view == "list" {
        for (i, v) in OFFERS.iter().filter(|v| v.kind == o.kind).enumerate() {
            let y = PHOTO_END + 85 + i * 84;
            let selected = v.id == o.id;
            let status = if owned.as_bytes().get(i) == Some(&b'1') {
                "Owned".to_string()
            } else {
                price(v.price)
            };
            if selected {
                b.button(14, y, 484, 82, dark)
            } else if i > 0 {
                b.rect(28, y - 1, 456, 1, RULE)
            }
            b.text(
                31,
                y as i32 + 51,
                v.name,
                25.,
                279.,
                false,
                if selected { WHITE } else { INK },
            );
            b.text(
                481,
                y as i32 + 51,
                &status,
                26.,
                154.,
                true,
                if selected { WHITE } else { INK },
            );
        }
    } else if matches!(*view, "detail" | "confirm") {
        let confirm = *view == "confirm";
        b.text(
            26,
            504,
            if confirm {
                "CONFIRM PURCHASE"
            } else {
                "LISTING"
            },
            22.,
            460.,
            false,
            dark,
        );
        b.text(26, 570, o.name, 34., 460., false, INK);
        b.text(26, 621, desc, 26., 460., false, MUTED);
        for (i, label) in [if confirm { "Cancel" } else { "Set GPS" }, *action]
            .iter()
            .enumerate()
        {
            if label.is_empty() {
                continue;
            }
            let active = if i == 0 {
                *choice == "1"
            } else {
                *choice == "2"
            };
            let y = 666 + 100 * i;
            b.button(23, y, 466, 80, if active { dark } else { RULE });
            b.text(
                43,
                y as i32 + 50,
                label,
                27.,
                416.,
                false,
                if active { WHITE } else { INK },
            );
        }
    } else {
        return None;
    }
    b.rect(26, 886, 460, 2, RULE);
    b.text(
        26,
        930,
        if !note.is_empty() {
            note
        } else if *view == "list" {
            desc
        } else {
            ""
        },
        26.,
        460.,
        false,
        dark,
    );
    Some((token, b.0))
}
fn photo(id: &str) -> Option<&'static [u8]> {
    Some(match id {
        "seashark" => include_bytes!("../assets/catalog/seashark.png"),
        "dinghy" => include_bytes!("../assets/catalog/dinghy.png"),
        "squalo" => include_bytes!("../assets/catalog/squalo.png"),
        "marquis" => include_bytes!("../assets/catalog/marquis.png"),
        "duster" => include_bytes!("../assets/catalog/duster.png"),
        "dodo" => include_bytes!("../assets/catalog/dodo.png"),
        "mammatus" => include_bytes!("../assets/catalog/mammatus.png"),
        "shamal" => include_bytes!("../assets/catalog/shamal.png"),
        "nimbus" => include_bytes!("../assets/catalog/nimbus.png"),
        "trailer-inside" => include_bytes!("../assets/catalog/trailer-inside.png"),
        "trailer" => include_bytes!("../assets/catalog/trailer.png"),
        "motel-inside" => include_bytes!("../assets/catalog/motel-inside.png"),
        "motel" => include_bytes!("../assets/catalog/motel.png"),
        "bayside-inside" => include_bytes!("../assets/catalog/bayside-inside.png"),
        "bayside" => include_bytes!("../assets/catalog/bayside.png"),
        "lento-inside" => include_bytes!("../assets/catalog/lento-inside.png"),
        "lento" => include_bytes!("../assets/catalog/lento.png"),
        "watson-inside" => include_bytes!("../assets/catalog/watson-inside.png"),
        "watson" => include_bytes!("../assets/catalog/watson.png"),
        "northern" => include_bytes!("../assets/catalog/northern.png"),
        "coffee" => include_bytes!("../assets/catalog/coffee.png"),
        "wash" => include_bytes!("../assets/catalog/wash.png"),
        "bar" => include_bytes!("../assets/catalog/bar.png"),
        "anchor" => include_bytes!("../assets/catalog/anchor.png"),
        "customs" => include_bytes!("../assets/catalog/customs.png"),
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn save(name: &str, w: u32, h: u32, rgba: &[Color]) {
        let path = std::path::Path::new("previews").join(name);
        let mut enc = png::Encoder::new(std::fs::File::create(path).unwrap(), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .unwrap()
            .write_image_data(rgba.as_flattened())
            .unwrap();
    }
    #[test]
    fn every_listing_has_real_pixels() {
        for o in OFFERS.iter() {
            let (_, img) = paint(&format!("1|{}|list|1|1|00000||Here|", o.id)).unwrap();
            assert_eq!(img.len(), W * H);
            if o.kind == "Home" {
                let (_, interior) = paint(&format!("2|{}|detail|1|2|00000||Here|", o.id)).unwrap();
                assert_ne!(
                    &img[HEADER * W..PHOTO_END * W],
                    &interior[HEADER * W..PHOTO_END * W]
                );
            }
            assert!(img[HEADER * W..PHOTO_END * W].iter().any(|p| p != &PAPER));
        }
        assert!(paint("1|unknown|list|1|1|00000||Here|").is_none());
    }
    #[test]
    fn selected_rows_and_actions_use_the_header_color() {
        for id in ["squalo", "bayside"] {
            for (view, y) in [
                ("list", PHOTO_END + 85 + 2 * 84),
                ("detail", 666),
                ("confirm", 666),
            ] {
                let (_, img) = paint(&format!("1|{id}|{view}|1|1|00000||Here|Buy")).unwrap();
                assert_ne!(img[0], PAPER);
                assert_eq!(img[y * W + if view == "list" { 14 } else { 23 }], PAPER);
                assert!(
                    img[(y + 2) * W + 34..(y + 2) * W + 477]
                        .iter()
                        .all(|c| *c == img[0])
                );
            }
        }
    }
    #[test]
    #[ignore = "generate sample phone frames"]
    fn preview() {
        std::fs::create_dir_all("previews").unwrap();
        for (name, data) in [
            (
                "exterior",
                "7|bayside|detail|1|1|00000||Private residence|Buy for $180,000",
            ),
            (
                "interior",
                "8|bayside|detail|1|2|00000||Private residence|Buy for $180,000",
            ),
            ("wake", "1|squalo|list|1|1|0000||Dalton Island marina|"),
            (
                "pickup",
                "9|shamal|detail|2|1|00010||Pickup at Northern Airfield|Pick up here",
            ),
            ("planes", "2|shamal|list|1|1|00000||Northern Airfield|"),
            ("keys", "3|bayside|list|1|1|00000||Private residence|"),
            ("business", "4|coffee|list|1|1|00000||$900 per game day|"),
            (
                "confirm",
                "5|dodo|confirm|1|1|00000||Northern Airfield|Buy for $295,000",
            ),
            (
                "hangar",
                "6|northern|detail|2|1|0||Unlocks planes in Fly & Float|Buy for $1,500,000",
            ),
        ] {
            let (_, img) = paint(data).unwrap();
            save(&format!("{name}.png"), 512, 1024, &img);
        }
    }
}
