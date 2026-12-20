//! Isolated optical and interaction checks, compiled out of production.
use super::*;
use i_slint_renderer_skia::liquid;
use slint::platform::WindowEvent;
use std::fs;

slint::slint! {
    #[edition = "1.19"]
    import { GlassPill, Icon, T } from "../controls.slint";
    export component LensTarget inherits Window {
        no-frame:true;
        width:760px; height:673px;
        background:@linear-gradient(97deg,#1c2b56,#538d9e 48%,#fcb16f);
        in-out property<length> rim;
        in-out property<float> probe-opacity;
        in-out property<float> coverage:1;
        Rectangle{x:85px;y:112px;width:385px;height:55px;background:#3c2556;}
        for number in [0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]:Rectangle {
            x:24px+number*31px; width:8px; height:100%; background:#fbfbff;
        }
        // A real production pill over four flat patches, not just the naked
        // shader. A white gradient added by the UI must fail this test too.
        for c[i] in [#943719,#142133,#ead366,#f7f6fa]:Rectangle {
            x:i*190px;y:284px;width:190px;height:256px;background:c;
        }
        if root.rim>0px:GlassPill{x:50px;y:327px;width:660px;
            Icon{x:150px;name:"play";width:24px;height:24px;ink:#15161b;}
            T{x:180px;width:80px;text:"Aa 字";font-size:17px;font-weight:700;color:#15161b;}
            Icon{x:540px;name:"play";width:24px;height:24px;ink:#15161b;}
            T{x:573px;width:80px;text:"Aa 字";font-size:17px;font-weight:700;color:#15161b;}
        }
        // The media variant uses a neutral dimmer, never a white veil.
        if root.rim>0px:GlassPill{x:50px;y:442px;width:660px;media-coverage:root.coverage;
            Icon{x:150px;name:"play";width:24px;height:24px;ink:white;}
            T{x:180px;width:80px;text:"Aa 字";font-size:17px;font-weight:700;color:white;}
            Icon{x:540px;name:"play";width:24px;height:24px;ink:white;}
            T{x:573px;width:80px;text:"Aa 字";font-size:17px;font-weight:700;color:white;}
        }
        // Reproduce a dark album beginning 10 px below a bright row
        // gap. A folded sampling curve creates a second light stripe.
        Rectangle{x:0px;y:540px;width:760px;height:133px;background:white;}
        Rectangle{x:0px;y:578px;width:760px;height:44px;background:black;}
        Rectangle{x:0px;y:540px;width:140px;height:133px;background:black;}
        Rectangle{x:620px;y:540px;width:140px;height:133px;background:black;}
        if root.rim>0px:GlassPill{x:50px;y:568px;width:660px;media-coverage:1;}
        Rectangle{opacity:root.probe-opacity;x:560px;y:32px;width:140px;height:42px;
            border-radius:21px;backdrop-blur:11px;
            Rectangle{background:#ffffff20;}
        }
        Rectangle{x:88px;y:95px;width:388px;height:112px;border-radius:48px;backdrop-blur:root.rim;}
    }
}

fn save(pix: &slint::SharedPixelBuffer<slint::Rgba8Pixel>, name: &str) {
    image::save_buffer(
        home().join(name),
        pix.as_bytes(),
        pix.width(),
        pix.height(),
        image::ColorType::Rgba8,
    )
    .unwrap();
}

pub(super) fn run(u: &Studio) {
    let skia = liquid::draws() > 0;
    if let Some(e) = liquid::shader_error() {
        panic!("SkSL error: {e}")
    }
    if std::env::var_os("SIDEB_REQUIRE_LENS").is_some() {
        assert!(skia, "Skia lens inactive");
    }
    if !skia {
        complete();
        return;
    }
    assert!(!u.get_flat_bar(), "Skia unexpectedly selected the flat bar");
    let target = LensTarget::new().unwrap();
    target.show().unwrap();
    after(u, 230, move |_| {
        let scale = target.window().scale_factor();
        let draws = liquid::draws();
        let raw = target.window().take_snapshot().unwrap();
        assert_eq!(liquid::draws(), draws, "hidden glass sampled the backdrop");
        target.set_probe_opacity(0.125);
        let _ = target.window().take_snapshot().unwrap();
        assert!(liquid::draws() > draws, "first fade frame skipped glass");
        target.set_probe_opacity(0.);
        let hidden = target.window().take_snapshot().unwrap();
        assert_eq!(hidden.as_bytes(), raw.as_bytes(), "glass left stale pixels");
        save(&raw, "raw.png");
        // A compact menu uses the text surface, while a bare control of
        // identical size should still leave the middle perfectly sharp.
        target.set_rim(16.);
        let menu = target.window().take_snapshot().unwrap();
        target.set_rim(19.);
        let lens = target.window().take_snapshot().unwrap();
        save(&lens, "lens.png");
        let diff = |a: &slint::SharedPixelBuffer<slint::Rgba8Pixel>,
                    b: &slint::SharedPixelBuffer<slint::Rgba8Pixel>,
                    x: f32,
                    y: f32| {
            let i = ((y * scale) as usize) * a.width() as usize + (x * scale) as usize;
            let (s, t) = (a.as_slice()[i], b.as_slice()[i]);
            s.r.abs_diff(t.r) as usize + s.g.abs_diff(t.g) as usize + s.b.abs_diff(t.b) as usize
        };
        let swatches = [120., 340., 493., 681.].map(|x| diff(&raw, &lens, x, 359.));
        // Check hue as well as brightness, including a nearly white cover.
        let dim_errors = [120., 340., 493., 681.].map(|x| {
            let i = (474. * scale) as usize * lens.width() as usize + (x * scale) as usize;
            let a = raw.as_slice()[i];
            let b = lens.as_slice()[i];
            let square = |v: u8| (f32::from(v) / 255.).powi(2);
            let energy = 0.2126 * square(a.r) + 0.7152 * square(a.g) + 0.0722 * square(a.b);
            let gain = (1.0 + 4.4 * energy).sqrt().recip();
            [(a.r, b.r), (a.g, b.g), (a.b, b.b)]
                .map(|(before, after)| {
                    let expected = (f32::from(before) * gain).round() as i32;
                    (expected - i32::from(after)).abs()
                })
                .into_iter()
                .max()
                .unwrap()
        });
        // Test both icon and glyph coverage. Dimming the whole lens instead
        // of adapting ink would violate the first assertion.
        let contrast = |x0: u32, x1: u32, light: bool| {
            let mut changed = 0;
            for y in 344..375 {
                for x in x0..x1 {
                    let i = (y as f32 * scale) as usize * lens.width() as usize
                        + (x as f32 * scale) as usize;
                    let g = lens.as_slice()[i].g;
                    if if light { g > 213 } else { g < 49 } {
                        changed += 1;
                    }
                }
            }
            changed
        };
        let inks = [
            contrast(199, 225, true),
            contrast(229, 300, true),
            contrast(590, 615, false),
            contrast(624, 687, false),
        ];
        fs::write(
            home().join("pill.txt"),
            format!(
                "swatch deltas {swatches:?} dim errors {dim_errors:?} icon/text contrast {inks:?}"
            ),
        )
        .unwrap();
        assert!(
            swatches.iter().all(|&n| n <= 12),
            "unexpected center tint {swatches:?}"
        );
        assert!(
            dim_errors.iter().all(|n| *n <= 4),
            "unexpected media tint {dim_errors:?}"
        );
        assert!(inks.iter().all(|&n| n > 30), "unreadable contrast {inks:?}");
        let profile = |top: bool| {
            let h = (32. * scale) as i32;
            let edge = ((if top { 568. } else { 632. }) * scale).round() as i32;
            let at = |d: i32| {
                let y = if top { edge + d } else { edge - 1 - d };
                let i = y as usize * lens.width() as usize + (380. * scale) as usize;
                i32::from(lens.as_slice()[i].g)
            };
            let mut floor = 255;
            let mut rebound = 0;
            for d in (2. * scale).ceil() as i32..h {
                let v = at(d);
                floor = floor.min(v);
                rebound = rebound.max(v - floor);
            }
            (at((scale * 0.5) as i32), rebound)
        };
        let profiles = [profile(true), profile(false)];
        fs::write(
            home().join("stripes.txt"),
            format!("top/bottom (edge, secondary rise): {profiles:?}"),
        )
        .unwrap();
        for (edge, rise) in profiles {
            assert!(
                edge <= 115 && rise <= 5,
                "secondary stripe or bright rule: {profiles:?}"
            );
        }
        // Measure the outward diagonal of each rounded cap on black. Test
        // the arc independently from the straight edge and its inner echo.
        let arc = |image: &slint::SharedPixelBuffer<slint::Rgba8Pixel>,
                   right: bool,
                   reflected: bool| {
            let mut total = 0.;
            for degrees in 34..=69 {
                let (sn, cs) = (degrees as f32).to_radians().sin_cos();
                let mut brightest = 0;
                for step in 0..28 {
                    let r = 32. - step as f32 * 0.1;
                    let x = if right { 678. + r * cs } else { 82. - r * cs };
                    let y = if right ^ reflected {
                        600. - r * sn
                    } else {
                        600. + r * sn
                    };
                    let i = (y * scale) as usize * image.width() as usize + (x * scale) as usize;
                    brightest = brightest.max(image.as_slice()[i].g);
                }
                total += f32::from(brightest);
            }
            (total / 36.).round() as i32
        };
        let arcs = [true, false].map(|right| arc(&lens, right, false));
        let reverse = [true, false].map(|right| arc(&lens, right, true));
        // A press superimposes a local glint on the brightest part of the arc.
        assert!(liquid::pointer(Some((697. * scale, 576. * scale, true))));
        let pressed = target.window().take_snapshot().unwrap();
        liquid::pointer(None);
        let active = [true, false].map(|right| arc(&pressed, right, false));
        fs::write(
            home().join("arcs.txt"),
            format!("upper right/lower left {arcs:?}, reverse {reverse:?}, pressed {active:?}"),
        )
        .unwrap();
        for (light, secondary) in arcs.into_iter().zip(reverse) {
            assert!(
                (132..=185).contains(&light) && light > secondary + 32 && secondary > 32,
                "out-of-range or uniform specular response {arcs:?} {reverse:?}"
            );
        }
        assert!(
            (arcs[0] + 6..=210).contains(&active[0]) && active[1].abs_diff(arcs[1]) <= 1,
            "press clipped or leaked to opposite arc {arcs:?} {active:?}"
        );
        let outside = diff(&raw, &lens, 222., 82.);
        let mut peak = 0;
        let mut center = 0;
        let mut menu_center = 0;
        for x in 171..400 {
            menu_center += diff(&raw, &menu, x as f32, 140.);
            peak = peak.max(diff(&raw, &lens, x as f32, 100.));
            center += diff(&raw, &lens, x as f32, 140.);
        }
        // The dark strip starts 17 px inside the top boundary. Its reflection
        // must reach a sample outside that strip and remain confined to the lens.
        let shift = (174..399)
            .filter(|&x| {
                let i =
                    (100. * scale) as usize * lens.width() as usize + (x as f32 * scale) as usize;
                let a = raw.as_slice()[i];
                let b = lens.as_slice()[i];
                a.g > b.g.saturating_add(35)
            })
            .count();
        assert!(
            outside < 5 && peak > 100 && shift > 40,
            "outside {outside} rim {peak} shifted {shift}"
        );
        assert!(liquid::pointer(Some((258. * scale, 97. * scale, false))));
        let lit = target.window().take_snapshot().unwrap();
        save(&lit, "light.png");
        let reaction = diff(&lens, &lit, 258., 99.);
        let distant = diff(&lens, &lit, 425., 100.);
        assert!(
            reaction > 12 && distant < 6,
            "pointer {reaction} far {distant}"
        );
        liquid::pointer(None);
        // Follow the same near-white swatch through the full movement of
        // the last cover row. A midline cutoff used to change it in one frame.
        let ramp = (0..=16)
            .map(|n| {
                target.set_coverage(n as f32 / 16.);
                let image = target.window().take_snapshot().unwrap();
                let i = (474. * scale) as usize * image.width() as usize + (681. * scale) as usize;
                image.as_slice()[i].g
            })
            .collect::<Vec<_>>();
        fs::write(home().join("coverage.txt"), format!("{ramp:?}")).unwrap();
        assert!(
            ramp[0] >= 241 && ramp[16] <= 117,
            "incorrect endpoints {ramp:?}"
        );
        assert!(
            ramp.windows(2)
                .all(|p| (6..=12).contains(&p[0].saturating_sub(p[1]))),
            "discontinuous glass transition {ramp:?}"
        );
        fs::write(home().join("lens.txt"),format!("outside={outside} edge_peak={peak} shifted={shift} center_mean={} local_light={reaction} distant_light={distant}",center/229)).unwrap();
        target.hide().unwrap();
        assert!(
            menu_center / 229 > 60,
            "compact menu exposed sharp text underneath"
        );
        assert!(center / 229 < 2, "center is blurred or doubled");
        complete();
    });
}

fn bar(u: &Studio) -> (f32, f32, f32) {
    (u.get_dock_x(), u.get_dock_y() + 29., u.get_dock_w())
}

// Drive the same Slint targets as the hover test. No cursor overlay,
// system pointer motion or desktop recording is involved.
pub(super) fn preview_bar(u: &Studio, n: u64, fps: u64) {
    let (left, cy, width) = bar(u);
    let now = n as f32 / fps as f32;
    let ease = |t: f32| {
        let t = t.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let window = u.window();
    if (0.4..3.1).contains(&now) {
        let x = left + 93. + (width - 128.) * (1. - ease((now - 0.4) / 1.72));
        let y = cy - 27. * (1. - ease((now - 1.98) / 0.37));
        let scale = window.scale_factor();
        liquid::pointer(Some((x * scale, y * scale, false)));
        window.dispatch_event(WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(x, y),
        });
    } else if n == 31 * fps / 10 {
        liquid::pointer(None);
        window.dispatch_event(WindowEvent::PointerExited);
    } else if now >= 3.35 {
        let offset = |t| 171. * (ease((t - 3.35) / 0.95) - ease((t - 4.65) / 0.95));
        let delta_y = offset(now - 1. / fps as f32) - offset(now);
        if delta_y.abs() > 0.001 {
            window.dispatch_event(WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(left + width * 0.56, cy - 124.),
                delta_x: 0.,
                delta_y,
            });
        }
    }
    window.request_redraw();
}

// A slow sweep including reversals and then a hold. Measure the center of
// the actual rendered glyph rather than reading its requested width.
pub(super) fn hover(u: &Studio) {
    u.set_still(false);
    let (left, y, _) = bar(u);
    let x = left + 93.;
    let mut f = fs::File::create(home().join("hover.csv")).unwrap();
    writeln!(f, "sample,x,y,weight").unwrap();
    fn step(u: &Studio, n: usize, center: (f32, f32), mut f: fs::File) {
        let (x, y) = center;
        let scale = u.window().scale_factor();
        if matches!(n, 0 | 10 | 17 | 24 | 50) {
            let px = if n == 0 || n == 17 || n == 50 {
                x - 100.
            } else {
                x
            };
            u.window().dispatch_event(WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(px, y),
            });
        }
        let pix = u.window().take_snapshot().unwrap();
        let (cx, cy) = ((x * scale).round() as usize, (y * scale).round() as usize);
        let span = (15. * scale).floor() as usize;
        let (mut sx, mut sy, mut w) = (0., 0., 0.);
        for row in cy - span..cy + span {
            for col in cx - span..cx + span {
                let p = pix.as_slice()[row * pix.width() as usize + col];
                let ink = (180. - p.g as f32).max(0.);
                sx += (col as f32 + 0.5 - x * scale) * ink;
                sy += (row as f32 + 0.5 - y * scale) * ink;
                w += ink;
            }
        }
        assert!(w > 1000.);
        writeln!(f, "{n},{:.4},{:.4},{:.0}", sx / w, sy / w, w).unwrap();
        if n == 0 || n == 41 {
            save(&pix, &format!("button-{n}.png"));
        }
        if n < 70 {
            after(u, 7, move |u| step(u, n + 1, center, f));
        } else {
            complete();
        }
    }
    after(u, 240, move |u| step(u, 0, (x, y), f));
}
