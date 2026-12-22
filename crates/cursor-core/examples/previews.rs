//! Draws previews/<variant>.png for every pack of packs.json from its downloaded zip, and names them in the list.
//! usage: cargo run --example previews -- FOLDER_OF_ZIPS BASE_URL

use std::path::Path;

use cursor_core::catalog::Catalog;
use cursor_core::{archive, pack, preview};

fn main() {
    let mut args = std::env::args().skip(1);
    let (zips, base) = (args.next().expect("a folder"), args.next().expect("a URL"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = root.join("previews");
    std::fs::create_dir_all(&out).expect("the previews' folder");
    let temp = std::env::temp_dir().join(format!("previews-{}", std::process::id()));
    let mut catalog = Catalog::built_in();
    for variant in catalog.families.iter_mut().flat_map(|f| &mut f.variants) {
        let zip = Path::new(&zips).join(variant.url.rsplit('/').next().expect("a file name"));
        let to = temp.join(&variant.id);
        archive::extract(&zip, &to).expect("a readable zip");
        let found = pack::discover(&to).expect("a readable folder");
        let files = &found[pack::preferred(&found).expect("a pack")].files;
        let picture = preview::draw(files).expect("a picture");
        let ((x, y), busy, picture) = (picture.hotspot, picture.busy.len(), picture.sheet());
        let file = std::fs::File::create(out.join(format!("{}.png", variant.id))).expect("a new file");
        let mut png = png::Encoder::new(file, picture.width, picture.height);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.set_compression(png::Compression::High);
        png.add_text_chunk("rustycursor".into(), format!("{busy} {x} {y}"))
            .expect("a valid text");
        png.write_header()
            .and_then(|mut w| w.write_image_data(&picture.rgba))
            .expect("a written picture");
        variant.preview = Some(format!("{base}{}.png", variant.id));
    }
    let _ = std::fs::remove_dir_all(temp);
    std::fs::write(
        root.join("packs.json"),
        serde_json::to_string_pretty(&catalog).unwrap() + "\n",
    )
    .expect("the list");
}
