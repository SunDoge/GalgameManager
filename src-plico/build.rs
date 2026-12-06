use std::{env, fs, io::Write, path::PathBuf};

use image::{ImageFormat, codecs::jpeg::JpegEncoder, imageops::FilterType};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const SOURCES: usize = 8;
    const VARIANTS: usize = 4;
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut manifest = fs::File::create(output.join("demo_covers.rs"))?;
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/demo");
    writeln!(
        manifest,
        "const LARGE_COVERS: [[&[u8]; {SOURCES}]; {VARIANTS}] = ["
    )?;
    for variant in 0..VARIANTS {
        writeln!(manifest, "[")?;
        for slot in 0..SOURCES {
            let source = fs::read(format!("assets/demo/cover-{slot}.jpg"))?;
            let image = image::load_from_memory_with_format(&source, ImageFormat::Jpeg)?;
            let (width, height) = (image.width(), image.height());
            let crop = match variant {
                1 => image.crop_imm(0, 0, width * 3 / 4, height * 3 / 4),
                2 => image.crop_imm(width / 4, height / 4, width * 3 / 4, height * 3 / 4),
                3 => image.crop_imm(width / 8, height / 8, width * 3 / 4, height * 3 / 4),
                _ => image,
            };
            let large = crop
                .resize_exact(1536, 2048, FilterType::Triangle)
                .into_rgb8();
            let filename = format!("demo-cover-{variant}-{slot}.jpg");
            JpegEncoder::new_with_quality(fs::File::create(output.join(&filename))?, 88)
                .encode_image(&large)?;
            writeln!(manifest, "include_bytes!({filename:?}),")?;
        }
        writeln!(manifest, "],")?;
    }
    writeln!(manifest, "];")?;
    Ok(())
}
