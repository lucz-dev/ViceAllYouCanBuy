//! Generate the transparent phone textures from the editable SVGs.
use resvg::{tiny_skia, usvg};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for (source, tile) in [("fly-and-float", "wake"), ("palma-realty", "keys")] {
        let svg = std::fs::read(format!("assets/icons/{source}.svg"))?;
        let tree = usvg::Tree::from_data(&svg, &usvg::Options::default())?;
        let mut pixels = tiny_skia::Pixmap::new(288, 288).unwrap();
        let scale = tiny_skia::Transform::from_scale(
            288.0 / tree.size().width(),
            288.0 / tree.size().height(),
        );
        resvg::render(&tree, scale, &mut pixels.as_mut());
        assert_eq!(pixels.pixel(0, 0).unwrap().alpha(), 0);
        assert_eq!(pixels.pixel(144, 144).unwrap().alpha(), 255);
        pixels.save_png(format!("scripts/vice_market_assets/tile-{tile}.png"))?;
    }
    Ok(())
}
