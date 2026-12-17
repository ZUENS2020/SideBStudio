//! All platform resources use the same vector as the Slint window.
//! Only the build process needs a rasterizer.
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg,
};
use std::{env, fs, path::PathBuf};

fn raster(tree: &usvg::Tree, n: u32) -> Pixmap {
    let mut pix = Pixmap::new(n, n).unwrap();
    let scale = n as f32 / tree.size().width();
    resvg::render(tree, Transform::from_scale(scale, scale), &mut pix.as_mut());
    pix
}
pub fn embed(svg: &str) {
    println!("cargo:rerun-if-changed={svg}");
    println!("cargo:rerun-if-changed=tools/icon.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = fs::read(svg).unwrap();
    let tree = usvg::Tree::from_data(&source, &usvg::Options::default()).unwrap();
    #[cfg(target_os = "macos")]
    {
        let mut icns = b"icns\0\0\0\0".to_vec();
        for (kind, size) in [
            (b"icp4", 16),
            (b"icp5", 32),
            (b"icp6", 64),
            (b"ic07", 128),
            (b"ic08", 256),
            (b"ic09", 512),
            (b"ic10", 1024),
            (b"ic11", 32),
            (b"ic12", 64),
            (b"ic13", 256),
            (b"ic14", 512),
        ] {
            let png = raster(&tree, size).encode_png().unwrap();
            icns.extend_from_slice(kind);
            icns.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
            icns.extend(png);
        }
        let size = icns.len() as u32;
        icns[4..8].copy_from_slice(&size.to_be_bytes());
        fs::write(out.join("SideB.icns"), icns).unwrap();
    }
    #[cfg(windows)]
    {
        // Windows accepts PNG icon resources. Rasterize once at build time.
        let heart = "M12 21L3 12C-2 4 7 0 12 6C17 0 26 4 21 12Z";
        for (name, path) in [
            ("like", heart),
            ("liked", heart),
            ("prev", "M3 4H6V20H3Z M20 4L7 12L20 20Z"),
            ("play", "M6 3L21 12L6 21Z"),
            ("pause", "M5 4H10V20H5Z M14 4H19V20H14Z"),
            ("next", "M18 4H21V20H18Z M4 4L17 12L4 20Z"),
        ] {
            let (fill, stroke) = match name {
                "liked" => ("#ff375f", "#b71039"),
                "like" => ("none", "#888891"),
                _ => ("white", "#25252b"),
            };
            let weight = if name == "like" { 2.5 } else { 1.25 };
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path d="{path}" fill="{fill}" stroke="{stroke}" stroke-width="{weight}" stroke-linejoin="round"/></svg>"##
            );
            let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
            raster(&tree, 48)
                .save_png(out.join(format!("{name}.png")))
                .unwrap();
        }
        println!("cargo:rerun-if-changed=tools/SideB.manifest");
        println!("cargo:rerun-if-changed=tools/wizard.svg");
        let logo = std::str::from_utf8(&source)
            .unwrap()
            .split_once('>')
            .unwrap()
            .1
            .split("</svg>")
            .next()
            .unwrap();
        let grooves = (113..273)
            .step_by(3)
            .map(|r| format!(r#"<circle r="{r}" stroke-width="0.6"/>"#))
            .collect::<String>();
        let art = include_str!("wizard.svg")
            .replace("{{logo}}", logo)
            .replace("{{grooves}}", &grooves);
        let panel = usvg::Tree::from_str(&art, &usvg::Options::default()).unwrap();
        let mut pix = Pixmap::new(656, 1256).unwrap();
        resvg::render(&panel, Transform::identity(), &mut pix.as_mut());
        pix.save_png(out.join("wizard.png")).unwrap();
        raster(&tree, 192).save_png(out.join("small.png")).unwrap();
        let sizes = [16u32, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256];
        let mut icon = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        let mut body = vec![];
        for n in sizes {
            let pix = raster(&tree, n);
            if n == 32 {
                // The notification API expects straight alpha, not premultiplied edges.
                let pixels: Vec<u8> = pix
                    .pixels()
                    .iter()
                    .flat_map(|px| {
                        let p = px.demultiply();
                        [p.red(), p.green(), p.blue(), p.alpha()]
                    })
                    .collect();
                fs::write(out.join("tray.rgba"), pixels).unwrap();
            }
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
        let version = env::var("CARGO_PKG_VERSION").unwrap().replace('.', ",");
        fs::write(
            &rc,
            format!(
                "1 ICON \"{}\"\r\n1 24 \"{}\"\r\n1 VERSIONINFO\r\nFILEVERSION {version},0\r\nPRODUCTVERSION {version},0\r\nBEGIN\r\nEND\r\n",
                file.display().to_string().replace('\\', "/"),
                manifest.display().to_string().replace('\\', "/")
            ),
        )
        .unwrap();
        embed_resource::compile(&rc, embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
    fs::write(out.join("SideB.icon-source.svg"), source).unwrap();
    // Cargo's intermediate layout is private and can differ between toolchains.
    // Export just the installer resources to the directory chosen by CI.
    println!("cargo:rerun-if-env-changed=SIDEB_PACKAGE_RESOURCES");
    if let Some(dest) = env::var_os("SIDEB_PACKAGE_RESOURCES") {
        let dest = PathBuf::from(dest);
        fs::create_dir_all(&dest).unwrap();
        #[cfg(target_os = "macos")]
        let resources = ["SideB.icns", "SideB.icon-source.svg"];
        #[cfg(windows)]
        let resources = [
            "SideB.ico",
            "wizard.png",
            "small.png",
            "SideB.icon-source.svg",
        ];
        for file in resources {
            fs::copy(out.join(file), dest.join(file)).unwrap();
        }
    }
}
