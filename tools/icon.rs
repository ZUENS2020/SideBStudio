//! Generate the Windows Explorer icon from the same vector used by Slint.
//! This runs only at build time. No graphics runtime is added to the player.
#[cfg(windows)]
pub fn embed(svg: &str) {
    use resvg::{
        tiny_skia::{Pixmap, Transform},
        usvg,
    };
    use std::{env, fs, path::PathBuf};
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed={svg}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let tree = usvg::Tree::from_data(&fs::read(svg).unwrap(), &usvg::Options::default()).unwrap();
    let sizes = [16u32, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut icon = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut body = vec![];
    for n in sizes {
        let mut pix = Pixmap::new(n, n).unwrap();
        let scale = n as f32 / tree.size().width();
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut pix.as_mut(),
        );
        let png = pix.encode_png().unwrap();
        let offset = (6 + 16 * sizes.len() + body.len()) as u32;
        icon.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        icon.extend((png.len() as u32).to_le_bytes());
        icon.extend(offset.to_le_bytes());
        body.extend(png);
    }
    icon.append(&mut body);
    let file = out.join("SideB.ico");
    fs::write(&file, icon).unwrap();
    let manifest = out.join("SideB.manifest");
    fs::write(&manifest, include_str!("SideB.manifest")).unwrap();
    let rc = out.join("SideB.rc");
    fs::write(
        &rc,
        format!(
            "1 ICON \"{}\"\r\n1 24 \"{}\"\r\n",
            file.display().to_string().replace('\\', "/"),
            manifest.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
