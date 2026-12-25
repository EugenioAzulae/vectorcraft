//! `.cdr` drawings: Open, Place and New from Template, by extension and by content, mapped to
//! artboards, layers, guides, live shapes, fills and strokes.

use super::*;
use craft_cdr::synth::{self, V, chunk, list};
use serde_json::json;
use vectorcraft_doc::{LiveShape, Node, NodeKind};

fn walk(nodes: &[std::sync::Arc<Node>], out: &mut Vec<Node>) {
    for n in nodes {
        match &n.kind {
            NodeKind::Layer { children, .. } | NodeKind::Group { children, .. } => walk(children, out),
            NodeKind::RulerGuide { .. } => {}
            _ => out.push((**n).clone()),
        }
    }
}

fn paths(doc: &vectorcraft_doc::Document) -> Vec<Node> {
    let mut out = Vec::new();
    walk(&doc.layers, &mut out);
    out
}

#[test]
fn every_version_opens_as_editable_art() {
    // Versions 14 on are ZIP packages.
    for version in [500, 600, 700, 800, 900, 1000, 1100, 1200, 1300, 1400, 1500, 1600, 2000, 2700] {
        let mut s = Session::new();
        let r = open_bytes(&mut s, "drawing.cdr", &synth::sample_file(version, version >= 700), None).unwrap();
        assert_eq!(r["format"], "cdr", "{version}");
        let w: Vec<&str> = r["warnings"].as_array().unwrap().iter().filter_map(|w| w.as_str()).collect();
        assert!(w.iter().any(|w| w.contains("CDR blends, drop shadows")), "{version}: {w:?}");
        let doc = &s.doc().unwrap().doc;
        assert_eq!(doc.artboards.len(), 1);
        assert_eq!((doc.artboards[0].rect.width().round(), doc.artboards[0].rect.height().round()), (612.0, 792.0));
        // The page's layer "Art", above the master page's desktop layer.
        let names: Vec<String> = doc.layers.iter().map(|l| l.name.clone().unwrap_or_default()).collect();
        assert_eq!(names.last().map(String::as_str), Some("Art"), "{version}: {names:?}");
        let p = paths(doc);
        // Five shapes on the page and one on the desktop.
        assert_eq!(p.len(), 6, "{version}");
        let rect = p.iter().find(
            |n| matches!(&n.kind, NodeKind::Path { live: Some(l), .. } if matches!(**l, LiveShape::Rectangle { w, .. } if (w - 100.0).abs() < 0.1)),
        );
        let rect = rect.unwrap_or_else(|| panic!("{version}: no live rectangle"));
        let NodeKind::Path { live: Some(live), .. } = &rect.kind else { unreachable_in_test() };
        let LiveShape::Rectangle { radii, .. } = **live else { unreachable_in_test() };
        assert!(radii.iter().all(|r| (r - 5.0).abs() < 0.1), "{version}: {radii:?}");
        assert!(p.iter().any(|n| matches!(&n.kind, NodeKind::Path { live: Some(l), .. } if matches!(**l, LiveShape::Ellipse { .. }))));
        // The rectangle is filled red and stroked 2 pt with round caps.
        let a = &rect.appearance;
        assert_eq!(a.items.len(), 2, "{version}");
        // The master page's vertical guideline at 36 pt right of the page centre, a ruler guide
        // on the top layer.
        if version >= 600 {
            let guides = doc.ruler_guides();
            let top = doc.layers.last().map(|l| l.id);
            assert!(
                guides.iter().any(|g| g.vertical && (g.pos - (306.0 + 36.0)).abs() < 0.05 && g.artboard == Some(1) && g.layer == top),
                "{version}: {guides:?}"
            );
        }
    }
}

fn unreachable_in_test() -> ! {
    panic!("the match above already checked the shape")
}

/// The live rectangle of `doc` that is 100 pt wide, with its node.
fn sample_rect(doc: &vectorcraft_doc::Document) -> Node {
    paths(doc)
        .into_iter()
        .find(|n| matches!(&n.kind, NodeKind::Path { live: Some(l), .. } if matches!(**l, LiveShape::Rectangle { w, .. } if (w - 100.0).abs() < 0.1)))
        .unwrap_or_else(|| panic!("no live rectangle"))
}

#[test]
fn versions_3_and_4_open_and_place_as_editable_art() {
    use vectorcraft_color::{Color, Paint};
    use vectorcraft_doc::appearance::{AppearanceItem, LineCap, LineJoin};
    for version in [300, 400] {
        let bytes = synth::sample(version, false);
        let mut s = Session::new();
        // By its name, and by its content under another name.
        for name in ["drawing.cdr", "renamed.bin"] {
            let r = open_bytes(&mut s, name, &bytes, None).unwrap();
            assert_eq!(r["format"], "cdr", "{version} {name}");
            let w: Vec<&str> = r["warnings"].as_array().unwrap().iter().filter_map(|w| w.as_str()).collect();
            assert!(w.iter().any(|w| w.contains("CDR blends, drop shadows")) && !w.iter().any(|w| w.contains("damaged")), "{version}: {w:?}");
            // The reader opens PowerClip frames from version 4 on.
            assert_eq!(w.iter().any(|w| w.contains("PowerClip")), version >= 400, "{version}: {w:?}");
        }
        let doc = &s.doc().unwrap().doc;
        assert_eq!((doc.artboards[0].rect.width().round(), doc.artboards[0].rect.height().round()), (612.0, 792.0), "{version}");
        let names: Vec<String> = doc.layers.iter().map(|l| l.name.clone().unwrap_or_default()).collect();
        assert_eq!(names.last().map(String::as_str), Some("Art"), "{version}: {names:?}");
        assert_eq!(paths(doc).len(), 6, "{version}");
        let rect = sample_rect(doc);
        let NodeKind::Path { live: Some(live), path, .. } = &rect.kind else { unreachable_in_test() };
        let LiveShape::Rectangle { radii, .. } = **live else { unreachable_in_test() };
        assert!(radii.iter().all(|r| (r - 5.0).abs() < 0.1), "{version}: {radii:?}");
        // 100 pt left of and above the page centre, y pointing down in the document.
        let b = path.bounds().unwrap();
        assert!((b.x0 - 206.0).abs() < 0.2 && (b.y1 - 296.0).abs() < 0.2, "{version}: {b:?}");
        let [AppearanceItem::Fill(fill), AppearanceItem::Stroke(stroke)] = rect.appearance.items.as_slice() else {
            panic!("{version}: {:?}", rect.appearance.items)
        };
        assert_eq!(fill.paint, Paint::solid(Color::cmyk(0.0, 1.0, 1.0, 0.0)), "{version}");
        assert!((stroke.width - 2.0).abs() < 0.05, "{version}: {}", stroke.width);
        assert_eq!((stroke.cap, stroke.join), (LineCap::Round, LineJoin::Round), "{version}");
        s.execute("file.new", &json!({"width":100,"height":100})).unwrap();
        s.execute("file.place", &json!({"name":"art.cdr", "dataBase64":vectorcraft_format::base64_encode(&bytes)})).unwrap();
        assert!(s.doc().unwrap().doc.layers.iter().any(|l| !l.children().unwrap().is_empty()), "{version}");
    }
}

#[test]
fn versions_1_and_2_open_and_place_as_editable_art() {
    use vectorcraft_color::{Color, Paint};
    use vectorcraft_doc::appearance::AppearanceItem;
    for marker in *b"elm" {
        let bytes = synth::wl_sample(marker);
        let mut s = Session::new();
        for name in ["drawing.cdr", "renamed.bin"] {
            let r = open_bytes(&mut s, name, &bytes, None).unwrap();
            assert_eq!(r["format"], "cdr", "{name}");
            let w: Vec<&str> = r["warnings"].as_array().unwrap().iter().filter_map(|w| w.as_str()).collect();
            assert!(w.len() == 1 && w[0].contains("CDR blends, drop shadows"), "{w:?}");
        }
        assert_eq!(detect("drawing.cdt", &bytes).map(|f| f.id), Some("cdt"));
        let doc = &s.doc().unwrap().doc;
        assert_eq!(doc.artboards.len(), 1);
        assert_eq!((doc.artboards[0].rect.width().round(), doc.artboards[0].rect.height().round()), (612.0, 792.0));
        assert_eq!(doc.layers.len(), 1);
        // Bottom first in the document: the curve, the ellipse, then the rectangle in front.
        let p = paths(doc);
        assert_eq!(p.len(), 3);
        assert!(matches!(&p[1].kind, NodeKind::Path { live: Some(l), .. } if matches!(**l, LiveShape::Ellipse { .. })));
        let rect = sample_rect(doc);
        assert_eq!(rect.id, p[2].id);
        let NodeKind::Path { path, .. } = &rect.kind else { unreachable_in_test() };
        let b = path.bounds().unwrap();
        assert!((b.x0 - 206.0).abs() < 0.2 && (b.y1 - 296.0).abs() < 0.2 && (b.height() - 50.0).abs() < 0.2, "{b:?}");
        let [AppearanceItem::Fill(fill), AppearanceItem::Stroke(stroke)] = rect.appearance.items.as_slice() else {
            panic!("{:?}", rect.appearance.items)
        };
        assert_eq!(fill.paint, Paint::solid(Color::cmyk(0.0, 1.0, 1.0, 0.0)));
        assert_eq!(stroke.paint, Paint::solid(Color::cmyk(0.0, 0.0, 0.0, 1.0)));
        assert!((stroke.width - 2.0).abs() < 0.05, "{}", stroke.width);
        // The curve is drawn at twice its size by its matrix: 100 pt wide.
        let NodeKind::Path { path, .. } = &p[0].kind else { panic!("{:?}", p[0].kind) };
        assert!((path.bounds().unwrap().width() - 100.0).abs() < 0.2);
        assert_eq!(doc.color_mode, vectorcraft_doc::ColorMode::Cmyk);
        s.execute("file.new", &json!({"width":100,"height":100})).unwrap();
        s.execute("file.place", &json!({"name":"art.cdr", "dataBase64":vectorcraft_format::base64_encode(&bytes)})).unwrap();
        assert!(s.doc().unwrap().doc.layers.iter().any(|l| !l.children().unwrap().is_empty()));
    }
    // The two letters alone are not taken for a drawing.
    assert_eq!(detect("notes.bin", b"WLAN settings, exported as plain text for the help desk").map(|f| f.id), None);
}

#[test]
fn objects_keep_the_file_order_front_to_back() {
    let v = V(1100);
    let rect =
        |w: f64| synth::object(v, 1, &[(30, [v.coord(w), v.coord(10.0), v.coord(0.0), v.coord(0.0), v.coord(0.0), v.coord(0.0)].concat())], None);
    // The first object listed is the front-most.
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![rect(30.0), rect(20.0)])]);
    let file = synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), page]);
    let (doc, _) = super::cdr::import(&file).unwrap();
    let p = paths(&doc);
    let widths: Vec<f64> = p
        .iter()
        .filter_map(|n| match &n.kind {
            NodeKind::Path { path, .. } => path.bounds(),
            _ => None,
        })
        .map(|b| b.width().round())
        .collect();
    assert_eq!(widths, vec![20.0, 30.0], "bottom first");
}

#[test]
fn spot_colors_become_spot_swatches_and_cmyk_drawings_open_in_cmyk() {
    let v = V(1100);
    let spot = synth::color(25, [7, 0, 40, 0]);
    let cmyk = synth::color(2, [0, 100, 0, 0]);
    let doc = list(b"doc ", vec![list(b"filt", vec![chunk(b"fild", v.fill(1, &spot)), chunk(b"fild", v.fill(2, &cmyk))])]);
    let obj = |fill: u32| {
        synth::object(
            v,
            1,
            &[
                (20, fill.to_le_bytes().to_vec()),
                (30, [v.coord(10.0), v.coord(10.0), v.coord(0.0), v.coord(0.0), v.coord(0.0), v.coord(0.0)].concat()),
            ],
            None,
        )
    };
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![obj(1), obj(2), obj(2)])]);
    let file = synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), doc, page]);
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    let s = doc.swatches.iter().find(|s| s.name == "Spot 0:7").unwrap();
    assert!(s.spot && s.global);
    assert!(warnings.iter().any(|w| w.contains("library colors")), "{warnings:?}");
    let filled_with_spot = paths(&doc).iter().any(|n| {
        n.appearance.items.iter().any(|i| matches!(i, vectorcraft_doc::appearance::AppearanceItem::Fill(f) if matches!(&f.paint, vectorcraft_color::Paint::Solid { swatch: Some(name), tint, .. } if name == "Spot 0:7" && (*tint - 0.4).abs() < 1e-6)))
    });
    assert!(filled_with_spot);
    assert_eq!(doc.color_mode, vectorcraft_doc::ColorMode::Cmyk);
}

#[test]
fn detection_by_content_place_and_template() {
    let bytes = synth::sample(1100, true);
    let mut s = Session::new();
    // A renamed drawing is found by its content.
    assert_eq!(open_bytes(&mut s, "renamed.bin", &bytes, None).unwrap()["format"], "cdr");
    assert_eq!(detect("drawing.cdt", &bytes).map(|f| f.id), Some("cdt"));
    assert_eq!(detect("drawing.png", &bytes).map(|f| f.id), Some("cdr"));
    // So is a package of version 14 or later, and other ZIP archives are not taken for one.
    for version in [1400, 2700] {
        let package = synth::sample_file(version, true);
        assert_eq!(open_bytes(&mut s, "renamed.zip", &package, None).unwrap()["format"], "cdr", "{version}");
        assert_eq!(detect("drawing.cdt", &package).map(|f| f.id), Some("cdt"));
    }
    let other = synth::zip(&[synth::Member { name: "content/other.dat".into(), data: vec![1, 2, 3], deflate: false }], b"");
    assert_eq!(detect("archive.zip", &other).map(|f| f.id), None);
    let r = open_bytes(&mut s, "letter.cdt", &bytes, Some("/t/letter.cdt".into())).unwrap();
    assert_eq!(r["format"], "cdt");
    assert!(s.doc().unwrap().path.is_none(), "a template opens untitled");
    s.execute("file.new", &json!({"width":100,"height":100})).unwrap();
    s.execute("file.place", &json!({"name":"art.cdr", "dataBase64":vectorcraft_format::base64_encode(&bytes)})).unwrap();
    assert!(s.doc().unwrap().doc.layers.iter().any(|l| !l.children().unwrap().is_empty()));
    // Packages place too.
    for version in [1400, 2700] {
        s.execute("file.new", &json!({"width":100,"height":100})).unwrap();
        let package = synth::sample_file(version, true);
        s.execute("file.place", &json!({"name":"art.cdr", "dataBase64":vectorcraft_format::base64_encode(&package)})).unwrap();
        assert!(s.doc().unwrap().doc.layers.iter().any(|l| !l.children().unwrap().is_empty()), "{version}");
    }
    for ext in ["cdr", "cdt"] {
        let f = format(ext).unwrap();
        assert!(f.read && !f.write);
        assert!(OPEN_EXTS.contains(&ext) && PLACE_EXTS.contains(&ext) && UNASSOCIATED_EXTS.contains(&ext), "{ext}");
        assert!(!SAVE_FORMATS.contains(&ext));
    }
}

#[test]
fn layers_of_one_name_on_a_page_stay_apart_and_pages_share_them() {
    let v = V(1100);
    let rect = || synth::object(v, 1, &[(30, [v.coord(5.0), v.coord(5.0), v.coord(0.0), v.coord(0.0), v.coord(0.0), v.coord(0.0)].concat())], None);
    let layer = |name: &str| synth::layer(v, [0, 0, 0, 0x98], name, vec![rect()]);
    // Front to back: A, B, A on each of two pages.
    let page = || synth::page(false, vec![layer("A"), layer("B"), layer("A")]);
    let file = synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), page(), page()]);
    let (doc, _) = super::cdr::import(&file).unwrap();
    let names: Vec<String> = doc.layers.iter().map(|l| l.name.clone().unwrap_or_default()).collect();
    assert_eq!(names, ["A", "B", "A"]);
    assert!(doc.layers.iter().all(|l| l.children().unwrap().len() == 2), "one object from each page");
}

/// Pages that stack layers of the same names in another order keep their own order: the later
/// page gets a new layer rather than art under a layer it stacks above. A layer a later page adds
/// below the shared ones goes below them, and a page that shares no layer puts its layers on top.
#[test]
fn each_page_keeps_its_own_layer_order() {
    let v = V(1100);
    let rect = || synth::object(v, 1, &[(30, [v.coord(5.0), v.coord(5.0), v.coord(0.0), v.coord(0.0), v.coord(0.0), v.coord(0.0)].concat())], None);
    let page = |names: &[&str]| synth::page(false, names.iter().map(|n| synth::layer(v, [0, 0, 0, 0x98], n, vec![rect()])).collect());
    // Front to back on each page.
    for (second, want, counts) in [
        (&["A", "B"][..], vec!["A", "B", "A"], vec![1, 2, 1]),
        (&["B", "A", "C"][..], vec!["C", "A", "B"], vec![1, 2, 2]),
        (&["D", "C"][..], vec!["A", "B", "C", "D"], vec![1, 1, 1, 1]),
    ] {
        let file = synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), page(&["B", "A"]), page(second)]);
        let (doc, _) = super::cdr::import(&file).unwrap();
        let names: Vec<String> = doc.layers.iter().map(|l| l.name.clone().unwrap_or_default()).collect();
        assert_eq!(names, want, "bottom to top, second page {second:?}");
        let got: Vec<usize> = doc.layers.iter().map(|l| l.children().unwrap().len()).collect();
        assert_eq!(got, counts, "second page {second:?}");
    }
}

/// Pages that alternate between two orders of the same layers reuse the layers made for each
/// order instead of adding layers page after page.
#[test]
fn pages_in_alternating_layer_orders_reuse_their_layers() {
    let v = V(1100);
    let rect = || synth::object(v, 1, &[(30, [v.coord(5.0), v.coord(5.0), v.coord(0.0), v.coord(0.0), v.coord(0.0), v.coord(0.0)].concat())], None);
    let page = |names: &[&str]| synth::page(false, names.iter().map(|n| synth::layer(v, [0, 0, 0, 0x98], n, vec![rect()])).collect());
    // Front to back on each page.
    let mut kids = vec![chunk(b"vrsn", 1100u16.to_le_bytes().to_vec())];
    kids.extend((0..6).map(|i| if i % 2 == 0 { page(&["B", "A"]) } else { page(&["A", "B"]) }));
    let (doc, _) = super::cdr::import(&synth::riff(1100, &kids)).unwrap();
    let names: Vec<String> = doc.layers.iter().map(|l| l.name.clone().unwrap_or_default()).collect();
    assert_eq!(names, ["A", "B", "A"], "bottom to top");
    let got: Vec<usize> = doc.layers.iter().map(|l| l.children().unwrap().len()).collect();
    assert_eq!(got, [3, 6, 3]);
}

#[test]
fn pages_and_the_guides_copied_onto_them_are_bounded() {
    let v = V(1100);
    let guide = |x: f64| {
        let mut g = vec![0; 12];
        g.extend(90_000_000i32.to_le_bytes());
        g.extend([v.coord(x), v.coord(0.0), v.coord(x), v.coord(10.0), v.coord(x), v.coord(0.0)].concat());
        synth::object(v, 0x16, &[(16000, g)], None)
    };
    let guides: Vec<_> = (0..200).map(|i| guide(f64::from(i))).collect();
    let mut kids = vec![chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), synth::page(true, vec![synth::layer(v, [0x0a, 0, 1, 0x98], "G", guides)])];
    kids.extend((0..1100).map(|_| synth::page(false, vec![])));
    let (doc, warnings) = super::cdr::import(&synth::riff(1100, &kids)).unwrap();
    assert_eq!(doc.artboards.len(), 1000);
    let guides = doc.ruler_guides().len();
    assert!(guides <= 100_000, "{guides}");
    assert!(warnings.iter().any(|w| w.contains("past the import limits")), "{warnings:?}");
}

/// Layers are held to 10,000, the master page's and the pages' together; at the limit, guide
/// paths of angled guidelines go on the top layer.
#[test]
fn layers_are_bounded() {
    let v = V(1100);
    let rect = || synth::object(v, 1, &[(30, [v.coord(5.0), v.coord(5.0), v.coord(0.0), v.coord(0.0), v.coord(0.0), v.coord(0.0)].concat())], None);
    let mut angled = vec![0; 12];
    angled.extend(45_000_000i32.to_le_bytes());
    angled.extend([v.coord(0.0), v.coord(0.0)].concat());
    let angled = synth::object(v, 0x16, &[(16000, angled)], None);
    let page_layers =
        (0..10_050).map(|i| synth::layer(v, [0, 0, 0, 0x98], &format!("L{i}"), if i == 0 { vec![angled.clone()] } else { vec![] })).collect();
    let master_layers = (0..10_050).map(|i| synth::layer(v, [0, 0, 1, 0x98], &format!("M{i}"), vec![rect()])).collect();
    for (page, guide_paths) in [(synth::page(false, page_layers), 1), (synth::page(true, master_layers), 0)] {
        let file = synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), page, synth::page(false, vec![])]);
        let (doc, warnings) = super::cdr::import(&file).unwrap();
        assert_eq!(doc.layers.len(), 10_000);
        assert!(warnings.iter().any(|w| w.contains("past the import limits")), "{warnings:?}");
        let guides = paths(&doc).iter().filter(|n| matches!(n.kind, NodeKind::Path { guide: true, .. })).count();
        assert_eq!(guides, guide_paths);
    }
}

/// A guide path of an angled guideline runs from edge to edge of its page, so it moves with that
/// page's artboard and not with the page beside it.
#[test]
fn angled_guides_move_with_their_page() {
    let v = V(1100);
    let angled = |deg: i32, x: f64, y: f64| {
        let mut g = vec![0; 12];
        g.extend((deg * 1_000_000).to_le_bytes());
        g.extend([v.coord(x), v.coord(y)].concat());
        synth::object(v, 0x16, &[(16000, g)], None)
    };
    let page = |g| synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "G", vec![g])]);
    let file = synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), page(angled(45, 0.0, 0.0)), page(angled(30, 50.0, -40.0))]);
    let (doc, _) = super::cdr::import(&file).unwrap();
    assert_eq!(doc.artboards.len(), 2);
    let guide = |id: &vectorcraft_doc::NodeId| doc.node(*id).is_some_and(|n| matches!(n.kind, NodeKind::Path { guide: true, .. }));
    let moving: Vec<Vec<_>> = (0..2).map(|i| doc.art_moving_with(i, false).into_iter().filter(guide).collect()).collect();
    assert_eq!(moving[0].len(), 1, "{moving:?}");
    assert_eq!(moving[1].len(), 1, "{moving:?}");
    assert_ne!(moving[0], moving[1]);
}

/// A page longer than the longest artboard opens at that length, and the warnings say so.
#[test]
fn pages_past_the_longest_artboard_are_cut_with_a_warning() {
    let v = V(1100);
    for (w, cut) in [(200_000.0, true), (100_000.0, false)] {
        let doc = list(b"doc ", vec![synth::mcfg(v, w, 792.0)]);
        let file = synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), doc, synth::page(false, vec![])]);
        let (doc, warnings) = super::cdr::import(&file).unwrap();
        assert_eq!(doc.artboards[0].rect.width().round(), if cut { 163_830.0 } else { w }, "{w}");
        assert_eq!(warnings.iter().any(|x| x.contains("longer than 163,830 pt")), cut, "{w}: {warnings:?}");
    }
}

#[test]
fn fills_and_outlines_keep_their_colors_widths_caps_joins_and_dashes() {
    use vectorcraft_color::{Color, Paint};
    use vectorcraft_doc::appearance::{AppearanceItem, LineCap, LineJoin};
    let v = V(1300);
    let red = synth::color(5, [0, 0, 255, 0]);
    let black = synth::color(2, [0, 0, 0, 100]);
    // Line type 4: a dashed outline.
    let pen = synth::Pen { line_type: 4, width: 2.0, cap: 1, join: 2 };
    let args = vec![
        (20, 1u32.to_le_bytes().to_vec()),
        (10, 2u32.to_le_bytes().to_vec()),
        (30, v.points(&[(0.0, 0.0, 0x08), (10.0, 0.0, 0x40), (10.0, 10.0, 0x48)])),
    ];
    let styles = list(
        b"doc ",
        vec![list(b"filt", vec![chunk(b"fild", v.fill(1, &red))]), list(b"otlt", vec![chunk(b"outl", v.outline(2, pen, &black, &[3, 1]))])],
    );
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![synth::object(v, 3, &args, None)])]);
    let (doc, _) = super::cdr::import(&synth::riff(1300, &[chunk(b"vrsn", 1300u16.to_le_bytes().to_vec()), styles, page])).unwrap();
    let p = paths(&doc);
    let [AppearanceItem::Fill(fill), AppearanceItem::Stroke(stroke)] = p[0].appearance.items.as_slice() else {
        panic!("{:?}", p[0].appearance.items)
    };
    assert_eq!(fill.paint, Paint::solid(Color::rgb(1.0, 0.0, 0.0)));
    assert_eq!(stroke.paint, Paint::solid(Color::cmyk(0.0, 0.0, 0.0, 1.0)));
    assert!((stroke.width - 2.0).abs() < 0.01, "{}", stroke.width);
    assert_eq!((stroke.cap, stroke.join), (LineCap::Round, LineJoin::Bevel));
    // Dashes are stored in multiples of the width.
    let dash = stroke.dash.as_ref().unwrap();
    assert!(dash.pattern.len() == 2 && (dash.pattern[0] - 6.0).abs() < 0.01 && (dash.pattern[1] - 2.0).abs() < 0.01, "{:?}", dash.pattern);
}

fn fountain_inks() -> [(u16, [u8; 12]); 2] {
    [(0, synth::color(5, [0, 0, 255, 0])), (100, synth::color(2, [100, 0, 0, 0]))]
}

/// A synthetic v16 file, with a tagged fill and an optional matrix placing the filled shape.
fn fountain_drawing(radial: bool, angle: i32, matrix: Option<[f64; 6]>, stops: &[(u16, [u8; 12])]) -> Vec<u8> {
    fountain_fixture(radial, angle, matrix, stops, &[], None)
}

fn fountain_fixture(
    radial: bool,
    angle: i32,
    matrix: Option<[f64; 6]>,
    stops: &[(u16, [u8; 12])],
    extra: &[(u32, Vec<u8>)],
    placement: Option<([f64; 8], &[u8])>,
) -> Vec<u8> {
    fn tagged(out: &mut Vec<u8>, tag: u32, body: &[u8]) {
        out.extend(tag.to_le_bytes());
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
    }
    let mut ramp = vec![0; 42];
    ramp[0] = if radial { 2 } else { 1 };
    ramp[20..24].copy_from_slice(&(angle * 1_000_000).to_le_bytes());
    // Keep the midpoint off center on two-color ramps. It does not apply to multi-stop ramps.
    ramp[38] = if stops.len() == 2 { 70 } else { 50 };
    ramp[40..42].copy_from_slice(&(stops.len() as u16).to_le_bytes());
    for &(offset, color) in stops {
        ramp.extend([1]);
        ramp.extend(12u32.to_le_bytes());
        ramp.extend(color);
        ramp.extend([7]);
        ramp.extend(16u32.to_le_bytes());
        ramp.extend([0; 21]);
        ramp.extend(offset.to_le_bytes());
    }
    let mut body = 2u16.to_le_bytes().to_vec();
    tagged(&mut body, 1300, &ramp);
    if let Some((frame, opacity)) = placement {
        let mut placement: Vec<_> = frame.into_iter().flat_map(f64::to_le_bytes).collect();
        if opacity.is_empty() {
            placement.extend([0; 26]);
        } else {
            placement.extend(1u32.to_le_bytes());
            placement.extend([0; 12]);
            for &alpha in opacity {
                placement.extend([alpha, 0, 0, 50, 0]);
            }
        }
        tagged(&mut body, 1700, &placement);
    }
    body.extend([0; 8]);
    let mut fill = 1u32.to_le_bytes().to_vec();
    tagged(&mut fill, 1300, &body);
    let v = V(1600);
    let mut args = vec![(20, 1u32.to_le_bytes().to_vec()), (30, v.rect(100.0, 60.0, 0.0))];
    args.extend_from_slice(extra);
    let one = synth::object(v, 1, &args, matrix);
    let styles = list(b"doc ", vec![list(b"filt", vec![chunk(b"fild", fill)])]);
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![one])]);
    synth::file_of(v.0, vec![styles, page])
}

fn fountain_paint(node: &Node) -> &vectorcraft_color::GradientPaint {
    use vectorcraft_color::Paint;
    use vectorcraft_doc::appearance::AppearanceItem;
    node.appearance
        .items
        .iter()
        .find_map(|item| match item {
            AppearanceItem::Fill(fill) => match &fill.paint {
                Paint::Gradient(paint) => Some(&**paint),
                _ => None,
            },
            _ => None,
        })
        .expect("an editable gradient fill")
}

#[test]
fn a_linear_cdr_fountain_opens_and_places_with_its_original_inks_and_midpoint() {
    use vectorcraft_color::{Color, GradientKind};
    let file = fountain_drawing(false, 0, None, &fountain_inks());
    let mut s = Session::new();
    let opened = open_bytes(&mut s, "gradient.cdr", &file, None).unwrap();
    assert!(opened["warnings"].as_array().is_none_or(|w| w.is_empty()), "{opened}");
    let p = paths(&s.doc().unwrap().doc);
    let [shape] = p.as_slice() else { panic!("expected just the filled shape") };
    let opened = fountain_paint(shape);
    assert_eq!(opened.gradient.kind, GradientKind::Linear);
    assert_eq!(opened.gradient.stops[0].color, Color::rgb(1.0, 0.0, 0.0));
    assert_eq!(opened.gradient.stops[1].color, Color::cmyk(1.0, 0.0, 0.0, 0.0));
    assert!((opened.gradient.stops[0].midpoint - 0.7).abs() < 1e-6);
    let geom = opened.geom.expect("document placement");
    assert!(geom.end.x > geom.start.x);

    s.execute("file.new", &json!({"width":160,"height":100})).unwrap();
    s.execute("file.place", &json!({"name":"gradient.cdr", "dataBase64":vectorcraft_format::base64_encode(&file)})).unwrap();
    let p = paths(&s.doc().unwrap().doc);
    let [clip, shape] = p.as_slice() else { panic!("expected a page clip and the filled shape") };
    assert!(matches!(clip.kind, NodeKind::Path { clipping: true, .. }));
    let placed = fountain_paint(shape);
    assert_eq!(placed.gradient, opened.gradient);
    let geom = placed.geom.expect("placement passed to the new document");
    let bounds = match &shape.kind {
        NodeKind::Path { path, .. } => path.bounds().unwrap(),
        _ => panic!("expected a path"),
    };
    assert!((geom.start.x - bounds.x0).abs() < 0.01);
    assert!((geom.end.x - bounds.x1).abs() < 0.01);
}

#[test]
fn a_linear_fountain_spans_the_box_along_its_angle() {
    use kurbo::{Affine, Point};
    use vectorcraft_color::GradientKind;
    for (angle, approximation) in [(90, false), (45, true)] {
        let file = fountain_drawing(false, angle, None, &fountain_inks());
        let (doc, warnings) = super::cdr::import(&file).unwrap();
        assert_eq!(warnings.iter().any(|w| w.contains("fountain fill placements")), approximation, "{warnings:?}");
        let p = paths(&doc);
        let geom = fountain_paint(&p[0]).geom.expect("document placement");
        let xf = Affine::translate(doc.artboards[0].rect.center().to_vec2()) * Affine::FLIP_Y;
        for (x, y, level) in [(0.0, 0.0, 0.0), (50.0, 30.0, 0.5), (100.0, 60.0, 1.0)] {
            assert!((geom.param_at(GradientKind::Linear, xf * Point::new(x, y)) - level).abs() < 1e-4, "{angle}°: {geom:?}");
        }
    }
}

#[test]
fn a_linear_fountain_uses_the_objects_recorded_endpoints() {
    use kurbo::{Affine, Point};
    use vectorcraft_color::GradientKind;
    let v = V(1600);
    let mut endpoints = 5u32.to_le_bytes().to_vec();
    endpoints.extend([1, 0, 0, 0]);
    for x in [45.0, 30.0, 45.0, 80.0] {
        endpoints.extend(v.coord(x));
    }
    let file = fountain_fixture(false, 90, None, &fountain_inks(), &[(12010, endpoints)], None);
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let p = paths(&doc);
    let geom = fountain_paint(&p[0]).geom.unwrap();
    let page = Affine::translate(doc.artboards[0].rect.center().to_vec2()) * Affine::FLIP_Y;
    for (y, level) in [(30.0, 0.0), (55.0, 0.5), (80.0, 1.0)] {
        assert!((geom.param_at(GradientKind::Linear, page * Point::new(45.0, y)) - level).abs() < 1e-4, "{geom:?}");
    }
}

#[test]
fn a_tagged_linear_fountain_keeps_its_off_axis_color_bands() {
    use kurbo::{Affine, Point};
    use vectorcraft_color::GradientKind;
    // The tagged frame's x axis places the run, and its unaligned y axis runs along a color band.
    let frame = [0.1, -0.1, 0.4, 0.3, 0.0, 0.2, 0.8, 0.0];
    let file = fountain_fixture(false, 0, None, &fountain_inks(), &[], Some((frame, &[])));
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let p = paths(&doc);
    let geom = fountain_paint(&p[0]).geom.unwrap();
    let page = Affine::translate(doc.artboards[0].rect.center().to_vec2()) * Affine::FLIP_Y;
    for (x, y, level) in [(40.0, 18.0, 0.0), (75.0, 48.0, 0.5), (80.0, 30.0, 1.0)] {
        assert!((geom.param_at(GradientKind::Linear, page * Point::new(x, y)) - level).abs() < 1e-4, "{geom:?}");
    }
}

#[test]
fn a_radial_cdr_fountain_tracks_the_ellipse_through_a_sheared_mirror() {
    use kurbo::{Affine, Point};
    use vectorcraft_color::{Color, GradientKind};
    let matrix = [-1.4, 0.2, 0.6, 0.8, 5.0, 11.0];
    let file = fountain_drawing(true, 0, Some(matrix), &fountain_inks());
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let p = paths(&doc);
    let placed = fountain_paint(&p[0]);
    assert_eq!(placed.gradient.kind, GradientKind::Radial);
    assert_eq!(placed.gradient.stops[0].color, Color::cmyk(1.0, 0.0, 0.0, 0.0));
    assert_eq!(placed.gradient.stops[1].color, Color::rgb(1.0, 0.0, 0.0));
    assert!((placed.gradient.stops[0].midpoint - 0.3).abs() < 1e-6);
    let geom = placed.geom.expect("document placement");
    let xf = Affine::translate(doc.artboards[0].rect.center().to_vec2()) * Affine::FLIP_Y * Affine::new(matrix);
    for (x, y, level) in [(50.0, 30.0, 0.0), (100.0, 30.0, 1.0), (50.0, 60.0, 1.0), (50.0, 45.0, 0.5)] {
        assert!((geom.param_at(GradientKind::Radial, xf * Point::new(x, y)) - level).abs() < 1e-4, "{geom:?}");
    }
}

#[test]
fn a_thin_radial_fountain_keeps_its_ellipse_in_the_renderer() {
    use kurbo::{Affine, Point};
    let matrix = [1.0, 0.0, 0.0, 0.0006, 5.0, 11.0];
    let file = fountain_drawing(true, 0, Some(matrix), &fountain_inks());
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let p = paths(&doc);
    let geom = fountain_paint(&p[0]).geom.expect("document placement");
    let xf = Affine::translate(doc.artboards[0].rect.center().to_vec2()) * Affine::FLIP_Y * Affine::new(matrix);
    // The renderer and PDF export apply this map to a circular gradient.
    let to_circle = geom.radial_squash().inverse();
    for (x, y, level) in [(100.0, 30.0, 1.0), (50.0, 60.0, 1.0), (50.0, 45.0, 0.5)] {
        let radius = (to_circle * (xf * Point::new(x, y))).distance(geom.start);
        assert!((radius / geom.length() - level).abs() < 1e-4, "{geom:?}");
    }
}

#[test]
fn a_cdr_fountain_keeps_editable_stop_opacity_through_open_place_and_render() {
    let frame = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let stops = [(0, synth::color(5, [0, 0, 255, 0])), (50, synth::color(5, [0, 255, 0, 0])), (100, synth::color(5, [255, 0, 0, 0]))];
    let file = fountain_fixture(false, 0, None, &stops, &[], Some((frame, &[255, 128, 0])));
    let mut s = Session::new();
    let opened = open_bytes(&mut s, "alpha.cdr", &file, None).unwrap();
    assert!(opened["warnings"].as_array().is_none_or(|w| w.is_empty()), "{opened}");
    let doc = &s.doc().unwrap().doc;
    let p = paths(doc);
    let paint = fountain_paint(&p[0]);
    let opacity: Vec<_> = paint.gradient.stops.iter().map(|stop| stop.opacity).collect();
    assert_eq!(opacity, [1.0, 128.0 / 255.0, 0.0]);
    assert_eq!(p[0].opacity, 1.0, "stop opacity is not object opacity");
    let bounds = p[0].geometric_bounds().unwrap();
    let saved = vectorcraft_format::save_with(doc, &vectorcraft_format::SaveOptions::for_doc(doc)).unwrap();
    let reopened = vectorcraft_format::load(&saved).unwrap();
    let after = paths(&reopened);
    assert_eq!(paint, fountain_paint(&after[0]));

    let render = vectorcraft_render::Renderer::new().render_region(&reopened, bounds, 1.0, false);
    let rgba = render.to_straight();
    let alpha = |x: usize| rgba[(30 * render.width as usize + x) * 4 + 3];
    assert!(alpha(4) > 230 && (112..=144).contains(&alpha(49)) && alpha(95) < 22, "{} {} {}", alpha(4), alpha(49), alpha(95));

    s.execute("file.new", &json!({"width":160,"height":100})).unwrap();
    s.execute("file.place", &json!({"name":"alpha.cdr","dataBase64":vectorcraft_format::base64_encode(&file)})).unwrap();
    let placed = paths(&s.doc().unwrap().doc);
    let [mask, shape] = placed.as_slice() else { panic!("expected a page clip and the gradient") };
    assert!(matches!(mask.kind, NodeKind::Path { clipping: true, .. }));
    assert_eq!(fountain_paint(shape).gradient, paint.gradient);
}

#[test]
fn radial_fountain_stop_opacity_stays_with_the_color_when_the_ramp_is_reversed() {
    let frame = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let file = fountain_fixture(true, 0, None, &fountain_inks(), &[], Some((frame, &[38, 212])));
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let p = paths(&doc);
    let paint = fountain_paint(&p[0]);
    let [center, edge] = paint.gradient.stops.as_slice() else { panic!("expected two editable stops") };
    assert_eq!((center.offset, center.color, center.opacity), (0.0, vectorcraft_color::Color::cmyk(1.0, 0.0, 0.0, 0.0), 212.0 / 255.0));
    assert_eq!((edge.offset, edge.color, edge.opacity), (1.0, vectorcraft_color::Color::rgb(1.0, 0.0, 0.0), 38.0 / 255.0));
}

#[test]
fn an_imported_fountain_keeps_its_geometry_stops_and_spot_tint_in_a_native_save() {
    let stops = [(25, synth::color(25, [7, 0, 40, 0])), (100, synth::color(5, [0, 0, 255, 0]))];
    let file = fountain_drawing(true, 0, Some([-1.4, 0.2, 0.6, 0.8, 5.0, 11.0]), &stops);
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    let p = paths(&doc);
    let paint = fountain_paint(&p[0]);
    let last = &paint.gradient.stops[1];
    assert_eq!(last.offset, 0.75);
    assert_eq!(last.swatch.as_deref(), Some("Spot 0:7"));
    assert!((last.tint - 0.4).abs() < 1e-6);
    assert!(warnings.iter().any(|w| w.contains("library colors")), "{warnings:?}");

    let saved = vectorcraft_format::save_with(&doc, &vectorcraft_format::SaveOptions::for_doc(&doc)).unwrap();
    let reopened = vectorcraft_format::load(&saved).unwrap();
    let p = paths(&reopened);
    assert_eq!(fountain_paint(&p[0]), paint);
    let swatch = reopened.swatch("Spot 0:7").unwrap();
    assert!(swatch.global && swatch.spot);
}

#[test]
fn an_over_limit_fountain_keeps_its_shape_and_does_not_warn_about_a_clip() {
    let stops = vec![(0, synth::color(5, [0, 0, 255, 0])); 1024];
    let file = fountain_drawing(false, 0, None, &stops);
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    let p = paths(&doc);
    let [shape] = p.as_slice() else { panic!("expected the unpainted shape") };
    assert!(matches!(shape.kind, NodeKind::Path { live: Some(_), .. }));
    assert!(shape.appearance.items.is_empty());
    assert!(warnings.iter().any(|w| w.contains("past the import limits")), "{warnings:?}");
    assert!(!warnings.iter().any(|w| w.contains("PowerClip")), "{warnings:?}");
}

/// An outline of width 0 opens as a hairline stroke, which draws; a thin outline keeps its width.
#[test]
fn outlines_of_width_0_open_as_hairlines() {
    use vectorcraft_doc::appearance::AppearanceItem;
    let v = V(1100);
    let black = synth::color(2, [0, 0, 0, 100]);
    let doc = list(
        b"doc ",
        vec![list(
            b"otlt",
            vec![
                chunk(b"outl", v.outline(2, synth::Pen { line_type: 2, width: 0.0, cap: 0, join: 0 }, &black, &[])),
                chunk(b"outl", v.outline(3, synth::Pen { line_type: 2, width: 0.1, cap: 0, join: 0 }, &black, &[])),
            ],
        )],
    );
    let rect = |outline: u32| synth::object(v, 1, &[(10, outline.to_le_bytes().to_vec()), (30, v.rect(10.0, 10.0, 0.0))], None);
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![rect(2), rect(3)])]);
    let (doc, _) = super::cdr::import(&synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), doc, page])).unwrap();
    let widths: Vec<f64> = paths(&doc)
        .iter()
        .map(|n| match n.appearance.items.as_slice() {
            [AppearanceItem::Stroke(s)] => s.width,
            other => panic!("{other:?}"),
        })
        .collect();
    // Bottom to top: the file lists the 0.1 pt outline last.
    assert!(widths.len() == 2 && (widths[0] - 0.1).abs() < 0.01 && (widths[1] - 0.25).abs() < 1e-9, "{widths:?}");
}

/// An outline behind the fill becomes a stroke painted before the fill.
#[test]
fn outlines_behind_the_fill_paint_first() {
    use vectorcraft_doc::appearance::AppearanceItem;
    let v = V(1100);
    let black = synth::color(2, [0, 0, 0, 100]);
    let doc = list(
        b"doc ",
        vec![
            list(b"filt", vec![chunk(b"fild", v.fill(1, &synth::color(5, [0, 0, 255, 0])))]),
            list(
                b"otlt",
                vec![
                    chunk(b"outl", v.outline(2, synth::Pen { line_type: 0x12, width: 4.0, cap: 0, join: 0 }, &black, &[])),
                    chunk(b"outl", v.outline(3, synth::Pen { line_type: 0x02, width: 4.0, cap: 0, join: 0 }, &black, &[])),
                ],
            ),
        ],
    );
    let rect = |outline: u32| {
        let args = vec![(20, 1u32.to_le_bytes().to_vec()), (10, outline.to_le_bytes().to_vec()), (30, v.rect(10.0, 10.0, 0.0))];
        synth::object(v, 1, &args, None)
    };
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![rect(2), rect(3)])]);
    let (doc, _) = super::cdr::import(&synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), doc, page])).unwrap();
    let p = paths(&doc);
    assert_eq!(p.len(), 2);
    // The file lists objects front to back; the document stacks them bottom to top.
    let (behind, over) = (&p[1].appearance.items, &p[0].appearance.items);
    assert!(matches!(behind.as_slice(), [AppearanceItem::Stroke(_), AppearanceItem::Fill(_)]), "{behind:?}");
    assert!(matches!(over.as_slice(), [AppearanceItem::Fill(_), AppearanceItem::Stroke(_)]), "{over:?}");
}

/// A container whose outline is behind its fill opens as a group of that outline below a clipping
/// group whose clipping path keeps only the fill.
#[test]
fn a_container_outline_behind_the_fill_stays_below_its_contents() {
    use vectorcraft_doc::appearance::AppearanceItem;
    let v = V(1100);
    let black = synth::color(2, [0, 0, 0, 100]);
    let rect = |w: f64, extra: Vec<(u32, Vec<u8>)>| {
        let mut args = vec![(20, 1u32.to_le_bytes().to_vec()), (30, v.rect(w, w, 0.0))];
        args.extend(extra);
        synth::object(v, 1, &args, None)
    };
    let doc = list(
        b"doc ",
        vec![
            list(b"filt", vec![chunk(b"fild", v.fill(1, &synth::color(5, [0, 0, 255, 0])))]),
            list(b"otlt", vec![chunk(b"outl", v.outline(2, synth::Pen { line_type: 0x12, width: 4.0, cap: 0, join: 0 }, &black, &[]))]),
            synth::clpt(vec![(5, vec![rect(10.0, vec![])])]),
        ],
    );
    let container = rect(40.0, vec![synth::container(5), (10, 2u32.to_le_bytes().to_vec())]);
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![container])]);
    let (doc, _) = super::cdr::import(&synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), doc, page])).unwrap();
    let layer = doc.layers.last().and_then(|l| l.children()).unwrap();
    let [both] = layer.as_slice() else { panic!("{layer:?}") };
    let NodeKind::Group { children: both, clip: false } = &both.kind else { panic!("{:?}", both.kind) };
    let [outline, group] = both.as_slice() else { panic!("{both:?}") };
    assert!(matches!(outline.appearance.items.as_slice(), [AppearanceItem::Stroke(_)]), "{:?}", outline.appearance.items);
    let NodeKind::Group { children, clip: true } = &group.kind else { panic!("{:?}", group.kind) };
    assert!(matches!(children[0].appearance.items.as_slice(), [AppearanceItem::Fill(_)]), "{:?}", children[0].appearance.items);
}

/// A container and the group it clips open as a clipping group: the container's shape first, as
/// the clipping path keeping its fill, then the clipped shapes.
#[test]
fn containers_open_as_clipping_groups() {
    let v = V(1100);
    let rect = |w: f64, extra: Vec<(u32, Vec<u8>)>| {
        let mut args = vec![(20, 1u32.to_le_bytes().to_vec()), (30, v.rect(w, w, 0.0))];
        args.extend(extra);
        synth::object(v, 1, &args, None)
    };
    let doc = list(
        b"doc ",
        vec![
            list(b"filt", vec![chunk(b"fild", v.fill(1, &synth::color(5, [0, 0, 255, 0])))]),
            synth::clpt(vec![(5, vec![rect(10.0, vec![]), rect(20.0, vec![])])]),
        ],
    );
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![rect(40.0, vec![synth::container(5)])])]);
    let (doc, warnings) = super::cdr::import(&synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), doc, page])).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let layer = doc.layers.last().and_then(|l| l.children()).unwrap();
    let [group] = layer.as_slice() else { panic!("{layer:?}") };
    let NodeKind::Group { children, clip: true } = &group.kind else { panic!("{:?}", group.kind) };
    assert_eq!(children.len(), 3);
    assert!(matches!(children[0].kind, NodeKind::Path { clipping: true, .. }));
    assert_eq!(children[0].appearance.items.len(), 1, "the container keeps its fill");
    assert!(children[1..].iter().all(|n| matches!(n.kind, NodeKind::Path { clipping: false, .. })));
}

/// The steps of a contour open as a group of editable shapes beside the contoured object, placed by
/// the group's matrix. A blend, whose steps the file does not store, is named in the warnings.
#[test]
fn contours_open_as_groups_and_blends_are_named_in_the_warnings() {
    let v = V(1200);
    let rect = |w: f64| synth::object(v, 1, &[(30, v.rect(w, w, 0.0))], None);
    let open = |linked: synth::Node| {
        let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![linked, rect(40.0)])]);
        super::cdr::import(&synth::file_of(1200, vec![page])).unwrap()
    };
    let matrix = Some([2.0, 0.0, 0.0, 2.0, 100.0, -30.0]);
    let (doc, warnings) = open(synth::linked_group(v, 15, matrix, None, vec![rect(10.0), rect(15.0)]));
    assert!(warnings.is_empty(), "{warnings:?}");
    let layer = doc.layers.last().and_then(|l| l.children()).unwrap();
    assert_eq!(layer.len(), 2, "{layer:?}");
    let steps = layer.iter().find_map(|n| match &n.kind {
        NodeKind::Group { children, clip: false } => Some(children),
        _ => None,
    });
    let mut widths: Vec<f64> = Vec::new();
    for step in steps.expect("the steps open as a group") {
        let NodeKind::Path { live: Some(_), path, .. } = &step.kind else { panic!("{:?}", step.kind) };
        let b = path.bounds().unwrap();
        // 100 pt right of and 30 pt below the page center, y pointing down in the document.
        assert!((b.x0 - 406.0).abs() < 0.2 && (b.y1 - 426.0).abs() < 0.2, "{b:?}");
        widths.push(b.width().round());
    }
    widths.sort_by(f64::total_cmp);
    assert_eq!(widths, [20.0, 30.0]);
    let (doc, warnings) = open(synth::linked_group(v, 7, None, None, vec![]));
    assert_eq!(paths(&doc).len(), 1);
    assert!(warnings.iter().any(|w| w.contains("CDR blends, drop shadows")), "{warnings:?}");
}

/// A container whose clipped group holds only objects the reader leaves out (text here), or
/// whose group holds a container of that same group, opens as a plain shape, and the warnings
/// say that such frames opened empty.
#[test]
fn containers_whose_contents_were_left_out_are_named_in_the_warnings() {
    let v = V(1100);
    let rect = |w: f64, extra: Vec<(u32, Vec<u8>)>| {
        let mut args = vec![(30, v.rect(w, w, 0.0))];
        args.extend(extra);
        synth::object(v, 1, &args, None)
    };
    let open = |clipped: Vec<synth::Node>| {
        let doc = list(b"doc ", vec![synth::clpt(vec![(5, clipped)])]);
        let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![rect(40.0, vec![synth::container(5)])])]);
        super::cdr::import(&synth::riff(1100, &[chunk(b"vrsn", 1100u16.to_le_bytes().to_vec()), doc, page])).unwrap()
    };
    let frames = "PowerClip frames whose contents were left out opened empty";
    let (doc, warnings) = open(vec![synth::object(v, 4, &[(30, v.rect(10.0, 10.0, 0.0))], None)]);
    let p = paths(&doc);
    let [frame] = p.as_slice() else { panic!("{p:?}") };
    assert!(matches!(frame.kind, NodeKind::Path { clipping: false, .. }), "{:?}", frame.kind);
    assert!(warnings.iter().any(|w| w.contains("CDR blends, drop shadows")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains(frames)), "{warnings:?}");
    // The inner container names the group already being read, so it is left out at the limit.
    let (_, warnings) = open(vec![rect(10.0, vec![synth::container(5)])]);
    assert!(warnings.iter().any(|w| w.contains("past the import limits")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains(frames)), "{warnings:?}");
}

#[test]
fn a_newer_cdr_names_the_text_objects_it_cannot_read() {
    let v = V(1800);
    let rect = synth::object(v, 1, &[(30, v.rect(60.0, 30.0, 0.0))], None);
    let artistic = synth::object(v, 4, &[], None);
    let paragraph = synth::object(v, 6, &[synth::frame_arg(v, 80.0, 40.0)], None);
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![rect, artistic, paragraph])]);
    let file = synth::file_of(v.0, vec![page]);
    let mut s = Session::new();
    let r = open_bytes(&mut s, "drawing.cdr", &file, None).unwrap();
    let warnings = r["warnings"].as_array().unwrap();
    assert_eq!(warnings.first().and_then(|w| w.as_str()), Some("CDR 18: text objects left out: 2 (live text in this CDR version is not supported)"));
    assert!(!warnings.iter().any(|w| w.as_str().is_some_and(|w| w.contains("PowerClip"))), "{warnings:?}");
    assert_eq!(paths(&s.doc().unwrap().doc).len(), 1);
}

#[test]
fn x7_text_remains_editable_and_names_its_missing_font() {
    let v = V(1700);
    let family = "Example CDR Icons Not Installed";
    let style =
        format!(r#"{{"character":{{"latin":{{"font":"{family}","size":"63500"}},"fill":{{"type":"1","primaryColor":"CMYK,USER,0,0,0,100,100"}}}}}}"#);
    let text = synth::tagged_text_object(v, true, &[&style], &[(0, b'A' as u16), (0, 0xf042)], None);
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![text])]);
    let file = synth::file_of(v.0, vec![page]);
    let mut s = Session::new();
    let result = open_bytes(&mut s, "drawing.cdr", &file, None).unwrap();
    assert!(!result["warnings"].to_string().contains("left out"), "{result}");
    let nodes = paths(&s.doc().unwrap().doc);
    let [node] = nodes.as_slice() else { panic!("{nodes:?}") };
    let NodeKind::Text(text) = &node.kind else { panic!("{:?}", node.kind) };
    assert_eq!(text.plain_text(), "A\u{f042}");
    assert_eq!(text.runs[0].style.font_family, family);
    assert!(s.execute("text.missingFonts", &json!({})).unwrap().to_string().contains(family));
}

/// Artistic text of a version 8 or 13 drawing opens as point type and paragraph text as area type
/// in its frame, in the font, size and color its style gives, and the warnings do not say that
/// text was left out.
#[test]
fn text_opens_as_point_and_area_type() {
    use synth::{TxPara, TxText};
    let family = "Beside CDR Test Sans";
    let dir = vectorcraft_testkit::TempDir::new("cdr-font-notes");
    std::fs::create_dir(dir.join("Fonts")).unwrap();
    std::fs::write(dir.join("Fonts").join("broken.ttf"), b"not a font").unwrap();
    for version in [800, 1300] {
        let v = V(version);
        let settings = vec![
            synth::mcfg(v, 612.0, 792.0),
            list(b"fntt", vec![synth::font_record(v, 2, 0, family)]),
            list(b"filt", vec![chunk(b"fild", v.fill(7, &synth::color(5, [0, 0, 255, 0])))]),
            synth::stlt_text(
                v,
                &[(0x40, 7)],
                &[synth::FontRow { id: 0x10, font: 2, charset: 0, size: 18.0, style: 0x40 }],
                &[(0x20, 2)],
                &[synth::TextStyle { id: 0x30, parent: 0, fill: 0x40, font: 0x10, align: 0x20 }],
            ),
        ];
        let style = (200, 0x30u32.to_le_bytes().to_vec());
        let artistic = TxText { frame: 9, artistic: true, on_path: false, frame_34: false, paras: vec![TxPara::plain(0x30, "Hi")] };
        let point = synth::text_object(v, 4, std::slice::from_ref(&style), Some([1.0, 0.0, 0.0, 1.0, 10.0, -20.0]), &artistic);
        let flowed = TxText { frame: 10, artistic: false, on_path: false, frame_34: false, paras: vec![TxPara::plain(0x30, "one")] };
        let area = synth::text_object(v, 6, &[style, synth::frame_arg(v, 200.0, 100.0)], None, &flowed);
        let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![point, area])]);
        let bytes = synth::file_of(version, vec![list(b"doc ", settings), page]);
        let (doc, warnings) = super::cdr::import(&bytes).unwrap();
        assert!(!warnings.iter().any(|w| w.contains("left out")), "{version}: {warnings:?}");
        let texts: Vec<vectorcraft_doc::TextObject> =
            paths(&doc).into_iter().filter_map(|n| if let NodeKind::Text(t) = n.kind { Some(*t) } else { None }).collect();
        // Bottom to top: the paragraph text, then the artistic text in front of it.
        let [flowed, artistic] = texts.as_slice() else { panic!("{version}: {texts:?}") };
        assert_eq!((artistic.plain_text(), flowed.plain_text()), ("Hi".to_string(), "one".to_string()), "{version}");
        assert_eq!(artistic.kind, vectorcraft_doc::TextKind::Point, "{version}");
        // 10 pt right of and 20 pt below the centre of the 612 × 792 page.
        let start = artistic.xf * kurbo::Point::ZERO;
        assert!((start.x - 316.0).abs() < 0.01 && (start.y - 416.0).abs() < 0.01, "{version}: {start:?}");
        let frame = flowed.area_frame().and_then(|f| f.bounds()).unwrap_or_else(|| panic!("{version}: {:?}", flowed.kind));
        assert!((frame.width() - 200.0).abs() < 0.01 && (frame.height() - 100.0).abs() < 0.01, "{version}: {frame:?}");
        let style = &artistic.runs[0].style;
        assert_eq!((style.font_family.as_str(), (style.size * 100.0).round() / 100.0), (family, 18.0), "{version}");
        assert_eq!(artistic.para.justify, vectorcraft_doc::Justify::Center, "{version}");
        let vectorcraft_color::Paint::Solid { color, .. } = &style.fill else { panic!("{version}: {:?}", style.fill) };
        let [r, _, b] = color.to_rgb();
        assert!(r > 0.99 && b < 0.01, "{version}: {color:?}");

        let path = dir.join(format!("drawing-{version}.cdr"));
        std::fs::write(&path, &bytes).unwrap();
        let mut s = Session::new();
        let opened = s.execute("document.open", &json!({"path": path, "loadDocumentFonts": true})).unwrap();
        assert!(opened["warnings"].to_string().contains("broken.ttf wasn't loaded"), "{version}: {opened}");
        assert!(s.doc().unwrap().import_losses.is_empty(), "{version}: {opened}");
    }
}

/// A drawing of version 13 holding the `bmpt` list `bitmaps` and one layer of `objects`.
fn bitmap_drawing(bitmaps: Vec<synth::Node>, objects: Vec<synth::Node>) -> Vec<u8> {
    let v = V(1300);
    let body = vec![
        chunk(b"vrsn", 1300u16.to_le_bytes().to_vec()),
        list(b"bmpt", bitmaps),
        synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "Art", objects)]),
    ];
    synth::riff(1300, &body)
}

/// A 3 × 2 bitmap of color `model` whose top row is `top` and bottom row `bottom`.
fn bitmap(model: u32, bpp: u32, top: Vec<u8>, bottom: Vec<u8>) -> synth::Bitmap {
    synth::Bitmap { model, bpp, width: 3, height: 2, palette: vec![], rows: vec![top, bottom] }
}

/// The images of `doc`, bottom to top.
fn images(doc: &vectorcraft_doc::Document) -> Vec<vectorcraft_doc::ImageObject> {
    paths(doc).into_iter().filter_map(|n| if let NodeKind::Image(im) = n.kind { Some(*im) } else { None }).collect()
}

/// The pixels of image `im` of `doc` as RGBA.
fn rgba(doc: &vectorcraft_doc::Document, im: &vectorcraft_doc::ImageObject) -> image::RgbaImage {
    let blob = doc.images.get(&im.key).expect("the image is stored");
    image::load_from_memory(&blob.bytes).expect("a PNG").to_rgba8()
}

/// A bitmap opens as an image over the box its object gives it, above the objects listed after it,
/// with its gray levels; the warnings do not say that objects were left out.
#[test]
fn bitmaps_open_as_images_in_their_boxes() {
    let v = V(1300);
    let gray = bitmap(5, 8, vec![0, 128, 255], vec![1, 2, 3]);
    let rect = synth::object(v, 1, &[(30, v.rect(40.0, 40.0, 0.0))], None);
    let bytes = bitmap_drawing(vec![synth::bmp(v, 1, &gray, None)], vec![synth::bitmap_object(v, 1, (0.0, 20.0), (30.0, 0.0), None), rect]);
    let (doc, warnings) = super::cdr::import(&bytes).unwrap();
    assert!(!warnings.iter().any(|w| w.contains("left out")), "{warnings:?}");
    let art = paths(&doc);
    assert!(matches!(art.last().map(|n| &n.kind), Some(NodeKind::Image(_))), "the bitmap is in front: {art:?}");
    let [im] = images(&doc).try_into().unwrap_or_else(|i| panic!("{i:?}"));
    assert_eq!((im.width, im.height), (3, 2));
    let corners = [(0.0, 0.0), (3.0, 2.0)].map(|(x, y)| im.xf * kurbo::Point::new(x, y));
    let size = corners[1] - corners[0];
    // The file stores the box's coordinates rounded to its own units.
    assert!((size.x - 30.0).abs() < 1e-3 && (size.y - 20.0).abs() < 1e-3, "the first pixel's corner is the box's top left: {corners:?}");
    let px = rgba(&doc, &im);
    let levels: Vec<u8> = px.pixels().map(|p| p[0]).collect();
    assert_eq!(levels, [0, 128, 255, 1, 2, 3]);
    assert!(px.pixels().all(|p| p[3] == 255));
}

#[test]
fn a_cropped_bitmap_does_not_cover_art_in_a_neighboring_page() {
    use kurbo::Rect;
    let v = V(1700);
    let gray = bitmap(5, 8, vec![25; 3], vec![25; 3]);
    let center_rect = synth::object(v, 1, &[(30, v.rect(30.0, 30.0, 0.0))], None);
    let tall = [(0.0, 20.0, 0x0c), (28.0, 20.0, 0x44), (28.0, -6.0, 0x44), (0.0, -6.0, 0x48)];
    let crop = synth::cropped_bitmap(v, 1, (-640.0, 40.0), (40.0, -40.0), Some([1.0, 0.0, 0.2, 1.0, -15.0, 4.0]), &tall);
    let pages = [vec![center_rect], vec![crop]].map(|art| synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "Art", art)]));
    let file = synth::file_of(v.0, vec![list(b"doc ", vec![synth::bmp(v, 1, &gray, None)]), pages[0].clone(), pages[1].clone()]);
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let kids = doc.layers[0].children().unwrap();
    let [_, group] = kids.as_slice() else { panic!("expected the original shape and image group") };
    let NodeKind::Group { children, clip: true } = &group.kind else { panic!("the CDR crop stays editable") };
    let [mask, image] = children.as_slice() else { panic!("expected the clip and image") };
    assert!(matches!(mask.kind, NodeKind::Path { clipping: true, .. }));
    assert!(matches!(image.kind, NodeKind::Image(_)));
    let board1 = doc.artboards[0].rect;
    let board2 = doc.artboards[1].rect;
    assert!(image.geometric_bounds().unwrap().intersect(board1).area() > 0.0);
    let clip = group.geometric_bounds().unwrap();
    assert!(clip.intersect(board1).area() <= 0.0);
    let c = board2.center();
    let expect = Rect::new(c.x - 16.2, c.y - 24.0, c.x + 17.0, c.y + 2.0);
    for (x, y) in [clip.x0, clip.y0, clip.x1, clip.y1].into_iter().zip([expect.x0, expect.y0, expect.x1, expect.y1]) {
        assert!((x - y).abs() < 0.01, "{clip:?}");
    }
    let bytes = vectorcraft_format::save_file(&doc);
    let reopened = vectorcraft_format::load(&bytes).unwrap();
    assert_eq!(reopened.node(group.id).unwrap().geometric_bounds(), Some(clip));

    let mut s = Session::new();
    s.execute("file.new", &json!({"width":160,"height":100})).unwrap();
    s.execute("file.place", &json!({"name":"crop.cdr", "dataBase64":vectorcraft_format::base64_encode(&file), "page":1})).unwrap();
    assert!(images(&s.doc().unwrap().doc).is_empty(), "the other page's clipped bitmap must not be placed");
}

/// A 1-bit bitmap's black pixels show in its object's outline color, and its white pixels are
/// clear when the object has no fill.
#[test]
fn a_1_bit_bitmap_shows_its_outline_color_on_a_clear_ground() {
    let v = V(1300);
    let mono = bitmap(6, 1, vec![0b1010_0000], vec![0b0110_0000]);
    let paints = list(
        b"doc ",
        vec![chunk(b"outl", v.outline(3, synth::Pen { line_type: 2, width: 0.5, cap: 0, join: 0 }, &synth::color(5, [0, 0, 255, 0]), &[]))],
    );
    let id = |n: u32| n.to_le_bytes().to_vec();
    let object = synth::bitmap_object_with(v, 1, (0.0, 2.0), (3.0, 0.0), None, &[(20, id(0)), (10, id(3))]);
    let (doc, _) = super::cdr::import(&bitmap_drawing(vec![paints, synth::bmp(v, 1, &mono, None)], vec![object])).unwrap();
    let [im] = images(&doc).try_into().unwrap_or_else(|i| panic!("{i:?}"));
    let px = rgba(&doc, &im);
    let shown: Vec<bool> = px.pixels().map(|p| p[3] == 255).collect();
    // Bits 1 0 1 over 0 1 1: the 0 bits are the foreground.
    assert_eq!(shown, [false, true, false, true, false, false]);
    assert!(px.pixels().all(|p| p[3] == 0 || p[3] == 255));
    let ink: Vec<[u8; 3]> = px.pixels().filter(|p| p[3] == 255).map(|p| [p[0], p[1], p[2]]).collect();
    assert_eq!(ink.len(), 2);
    assert!(ink.iter().all(|c| *c == ink[0] && *c != [255; 3] && *c != [0; 3]), "{ink:?}");
}

/// Objects that show the same bitmap share one stored image; a CMYK bitmap keeps its inks.
#[test]
fn a_bitmap_shown_twice_is_stored_once_and_cmyk_keeps_its_inks() {
    let v = V(1300);
    let cmyk = bitmap(3, 32, (1..=12).collect(), (13..=24).collect());
    let object = |x: f64| synth::bitmap_object(v, 1, (x, 2.0), (x + 3.0, 0.0), None);
    let (doc, _) = super::cdr::import(&bitmap_drawing(vec![synth::bmp(v, 1, &cmyk, None)], vec![object(0.0), object(10.0)])).unwrap();
    let ims = images(&doc);
    assert_eq!(ims.len(), 2);
    assert_eq!(ims[0].key, ims[1].key);
    assert_eq!(doc.images.len(), 1);
    let inks = doc.images.get(&ims[0].key).and_then(|b| b.cmyk()).expect("CMYK inks");
    assert_eq!(inks.data, (1..=24).collect::<Vec<u8>>());
}

/// A container that clips only a bitmap opens as a clipping group holding the image, and the
/// warnings do not say that its contents were left out.
#[test]
fn a_container_that_clips_a_bitmap_holds_the_image() {
    let v = V(1300);
    let gray = bitmap(5, 8, vec![0; 3], vec![0; 3]);
    let clipped = synth::clpt(vec![(0x77, vec![synth::bitmap_object(v, 1, (0.0, 2.0), (3.0, 0.0), None)])]);
    let container = synth::object(v, 1, &[(30, v.rect(40.0, 40.0, 0.0)), synth::container(0x77)], None);
    let (doc, warnings) = super::cdr::import(&bitmap_drawing(vec![synth::bmp(v, 1, &gray, None), clipped], vec![container])).unwrap();
    assert!(!warnings.iter().any(|w| w.contains("opened empty")), "{warnings:?}");
    let kids = doc.layers[0].children().unwrap();
    let [group] = kids.as_slice() else { panic!("{kids:?}") };
    let NodeKind::Group { children, clip: true } = &group.kind else { panic!("{:?}", group.kind) };
    assert!(matches!(children[0].kind, NodeKind::Path { clipping: true, .. }));
    assert!(children[1..].iter().any(|n| matches!(n.kind, NodeKind::Image(_))), "{children:?}");
}

/// A bitmap placed past the document's range is left out with a warning that names bitmaps and
/// the import limits, and without the warning for parts nested too deeply.
#[test]
fn a_bitmap_past_the_document_range_is_left_out() {
    let v = V(1300);
    let gray = bitmap(5, 8, vec![0; 3], vec![0; 3]);
    let far = synth::bitmap_object(v, 1, (0.0, 2.0), (3.0, 0.0), Some([1e9, 0.0, 0.0, 1e9, 0.0, 0.0]));
    let (doc, warnings) = super::cdr::import(&bitmap_drawing(vec![synth::bmp(v, 1, &gray, None)], vec![far])).unwrap();
    assert!(images(&doc).is_empty());
    assert!(warnings.iter().any(|w| w.starts_with("CDR bitmaps past the import limits")), "{warnings:?}");
    assert!(!warnings.iter().any(|w| w.contains("nested too deeply")), "{warnings:?}");
    assert!(!warnings.iter().any(|w| w.contains("opened empty")), "{warnings:?}");
}

/// A container that clips one bitmap in range and one past it keeps the first as an image, and
/// the warnings do not say that its contents were left out.
#[test]
fn a_container_that_keeps_one_of_its_bitmaps_is_not_named_empty() {
    let v = V(1300);
    let gray = bitmap(5, 8, vec![0; 3], vec![0; 3]);
    let near = synth::bitmap_object(v, 1, (0.0, 2.0), (3.0, 0.0), None);
    let far = synth::bitmap_object(v, 1, (0.0, 2.0), (3.0, 0.0), Some([1e9, 0.0, 0.0, 1e9, 0.0, 0.0]));
    let clipped = synth::clpt(vec![(0x77, vec![near, far])]);
    let container = synth::object(v, 1, &[(30, v.rect(40.0, 40.0, 0.0)), synth::container(0x77)], None);
    let (doc, warnings) = super::cdr::import(&bitmap_drawing(vec![synth::bmp(v, 1, &gray, None), clipped], vec![container])).unwrap();
    assert_eq!(images(&doc).len(), 1);
    assert!(warnings.iter().any(|w| w.starts_with("CDR bitmaps past the import limits")), "{warnings:?}");
    assert!(!warnings.iter().any(|w| w.contains("opened empty")), "{warnings:?}");
}

/// A container whose only bitmap is left out opens as a plain shape, and the warnings say that
/// PowerClip contents were left out.
#[test]
fn a_container_whose_bitmap_is_left_out_is_named_in_the_warnings() {
    let v = V(1300);
    let gray = bitmap(5, 8, vec![0; 3], vec![0; 3]);
    let far = synth::bitmap_object(v, 1, (0.0, 2.0), (3.0, 0.0), Some([1e9, 0.0, 0.0, 1e9, 0.0, 0.0]));
    let clipped = synth::clpt(vec![(0x77, vec![far])]);
    let container = synth::object(v, 1, &[(30, v.rect(40.0, 40.0, 0.0)), synth::container(0x77)], None);
    let (doc, warnings) = super::cdr::import(&bitmap_drawing(vec![synth::bmp(v, 1, &gray, None), clipped], vec![container])).unwrap();
    assert!(images(&doc).is_empty());
    assert!(warnings.iter().any(|w| w.contains("PowerClip frames whose contents were left out opened empty")), "{warnings:?}");
}

/// An object with a lens or transparency opens opaque, and the warnings say so.
#[test]
fn lenses_and_transparency_are_named_in_the_warnings() {
    let v = V(1200);
    let args = vec![(30, v.rect(10.0, 10.0, 0.0)), (8000, vec![5, 0, 0, 0])];
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![synth::object(v, 1, &args, None)])]);
    let (doc, warnings) = super::cdr::import(&synth::riff(1200, &[chunk(b"vrsn", 1200u16.to_le_bytes().to_vec()), page])).unwrap();
    assert_eq!(paths(&doc).len(), 1);
    assert_eq!(warnings, ["CDR lenses and object transparency were not applied, and the objects they are on show opaque"]);
}

/// Tiles of 36 × 18 points showing picture 9, in the units of the file.
const TILE: synth::Tile = synth::Tile { picture: 9, size: [127_000, 63_500], start: [0, 0], stagger: 0, flags: 0 };
/// The start of the warning that names the fills left out.
const FILLS_LEFT_OUT: &str = "CDR fountain, vector pattern and PostScript fills were left out";

/// Magenta for the 0 bits of a two-color pattern and red for its 1 bits.
fn magenta_and_red() -> Option<[[u8; 12]; 2]> {
    Some([synth::color(2, [0, 100, 0, 0]), synth::color(5, [0, 0, 255, 0])])
}

/// Two-color picture 9, 8 pixels wide and 2 high, which no flip or turn leaves as it is.
fn two_color_picture() -> synth::Node {
    synth::bmpf(9, 8, &[vec![0b1010_0000], vec![0b0000_1111]])
}

/// A drawing of version 13 with the fill records `fills`, the `bmpt` list `pictures` and one layer
/// of `objects`.
fn tiled_drawing(fills: Vec<Vec<u8>>, pictures: Vec<synth::Node>, objects: Vec<synth::Node>) -> Vec<u8> {
    let fills = fills.into_iter().map(|f| chunk(b"fild", f)).collect();
    let v = V(1300);
    let paints = list(b"doc ", vec![synth::mcfg(v, 612.0, 792.0), list(b"filt", fills)]);
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "Art", objects)]);
    synth::riff(1300, &[chunk(b"vrsn", 1300u16.to_le_bytes().to_vec()), paints, list(b"bmpt", pictures), page])
}

/// A square of 40 points from the origin with fill `fill`, placed by `matrix`, with the further
/// arguments `extra`.
fn filled_square(fill: u32, matrix: Option<[f64; 6]>, extra: Vec<(u32, Vec<u8>)>) -> synth::Node {
    let v = V(1300);
    let mut args = vec![(20, fill.to_le_bytes().to_vec()), (30, v.rect(40.0, 40.0, 0.0))];
    args.extend(extra);
    synth::object(v, 1, &args, matrix)
}

/// The pattern each fill of `n` paints with, and where it places the first tile.
fn pattern_fills(n: &Node) -> Vec<(String, craft_geom::Affine)> {
    use vectorcraft_doc::appearance::AppearanceItem;
    let paint = |i: &AppearanceItem| match i {
        AppearanceItem::Fill(f) => match &f.paint {
            vectorcraft_color::Paint::Pattern { pattern, xf } => Some((pattern.clone(), *xf)),
            _ => None,
        },
        AppearanceItem::Stroke(_) => None,
    };
    n.appearance.items.iter().filter_map(paint).collect()
}

/// Whether `xf` only moves, to (`x`, `y`).
fn moves_to(xf: craft_geom::Affine, x: f64, y: f64) -> bool {
    xf.as_coeffs().iter().zip([1.0, 0.0, 0.0, 1.0, x, y]).all(|(a, b)| (a - b).abs() < 1e-3)
}

/// A shape filled with a two-color pattern opens filled with a pattern swatch: the first tile
/// starts at the bottom left corner of the shape, its picture is upright, and the tiles repeat
/// upward. The tile is drawn with paths in the file's two colors.
#[test]
fn a_two_color_pattern_opens_as_a_swatch_of_paths() {
    let v = V(1300);
    let bytes = tiled_drawing(vec![v.tiles(1, TILE, magenta_and_red())], vec![two_color_picture()], vec![filled_square(1, None, vec![])]);
    let (doc, warnings) = super::cdr::import(&bytes).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let [square] = paths(&doc).try_into().unwrap_or_else(|p| panic!("{p:?}"));
    let [(name, xf)] = pattern_fills(&square).try_into().unwrap_or_else(|p| panic!("{p:?}"));
    // The page's center, where the square's bottom left corner lies, is at (306, 396).
    assert!(moves_to(xf, 306.0, 378.0), "{xf:?}");
    let [def] = doc.patterns.as_slice() else { panic!("{:?}", doc.patterns) };
    assert_eq!(def.name, name);
    assert!((def.width() - 36.0).abs() < 1e-3 && (def.height() - 18.0).abs() < 1e-3, "{:?}", def.tile);
    assert!(doc.swatches.iter().any(|s| s.name == name && matches!(&s.paint, vectorcraft_color::Paint::Pattern { pattern, .. } if *pattern == name)));
    let colors: Vec<_> = def
        .art
        .iter()
        .filter_map(|n| match n.appearance.items.first()?.paint() {
            vectorcraft_color::Paint::Solid { color, .. } => Some(*color),
            _ => None,
        })
        .collect();
    use vectorcraft_color::Color;
    assert_eq!(colors, [Color::rgb(1.0, 0.0, 0.0), Color::cmyk(0.0, 1.0, 0.0, 0.0)], "the 1 bits below the 0 bits");
    let img = vectorcraft_render::Renderer::new().render_region(&doc, craft_geom::Rect::new(306.0, 356.0, 346.0, 396.0), 1.0, true);
    let px = img.to_straight();
    // The middle of each picture pixel, 4.5 points wide and 9 high: magenta has blue in it, red none.
    let bits = |y: usize| -> Vec<bool> { (0..8).map(|i| px[(y * img.width as usize + (i * 9 + 4) / 2) * 4 + 2] < 60).collect() };
    let rows = [0b1010_0000u8, 0b0000_1111].map(|r| (0..8).map(|i| r >> (7 - i) & 1 == 1).collect::<Vec<bool>>());
    for (y, row) in [(26, 0), (35, 1), (8, 0), (17, 1)] {
        assert_eq!(bits(y), rows[row], "row {y}");
    }
}

/// Texture fills open as tiles of the image their bitmap is stored as: RGB pixels as they are and
/// CMYK pixels with their inks.
#[test]
fn texture_fills_open_as_swatches_of_their_bitmap() {
    let v = V(1300);
    let rgb = bitmap(1, 24, (1..=9).collect(), (10..=18).collect());
    let cmyk = bitmap(3, 32, (1..=12).collect(), (13..=24).collect());
    for (picture, inks) in [(rgb, false), (cmyk, true)] {
        let bytes = tiled_drawing(vec![v.tiles(1, TILE, None)], vec![synth::bmp(v, 9, &picture, None)], vec![filled_square(1, None, vec![])]);
        let (doc, warnings) = super::cdr::import(&bytes).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let [square] = paths(&doc).try_into().unwrap_or_else(|p| panic!("{p:?}"));
        let [(name, xf)] = pattern_fills(&square).try_into().unwrap_or_else(|p| panic!("{p:?}"));
        assert!(moves_to(xf, 306.0, 378.0), "{xf:?}");
        let [art] = doc.pattern(&name).unwrap().art.as_slice() else { panic!("{:?}", doc.patterns) };
        let NodeKind::Image(im) = &art.kind else { panic!("{:?}", art.kind) };
        assert_eq!((im.width, im.height), (3, 2));
        let end = im.xf * craft_geom::Point::new(3.0, 2.0);
        assert!((end.x - 36.0).abs() < 1e-3 && (end.y - 18.0).abs() < 1e-3, "{end:?}");
        if inks {
            let kept = doc.images.get(&im.key).and_then(|b| b.cmyk()).expect("CMYK inks");
            assert_eq!(kept.data, (1..=24).collect::<Vec<u8>>());
        } else {
            // The file stores blue first.
            let px = rgba(&doc, im);
            assert_eq!([px.get_pixel(0, 0).0, px.get_pixel(2, 1).0], [[3, 2, 1, 255], [18, 17, 16, 255]]);
        }
    }
}

/// Shapes filled with one picture share its swatch and its stored image, each placing the tiles at
/// its own corner. A turned and scaled shape has upright tiles of the same size at the corner of
/// its box. A fill with tiles of another size scales the swatch.
#[test]
fn shapes_filled_with_one_picture_share_its_swatch_and_image() {
    let v = V(1300);
    let gray = bitmap(5, 8, vec![0, 128, 255], vec![1, 2, 3]);
    let larger = synth::Tile { size: [254_000, 127_000], ..TILE };
    let bytes = tiled_drawing(
        vec![v.tiles(1, TILE, None), v.tiles(2, larger, None)],
        vec![synth::bmp(v, 9, &gray, None)],
        vec![
            filled_square(1, Some([1.0, 0.0, 0.0, 1.0, 100.0, 50.0]), vec![]),
            // Turned a quarter and doubled: a box of 80 points from (-80, 0).
            filled_square(1, Some([0.0, 2.0, -2.0, 0.0, 0.0, 0.0]), vec![]),
            filled_square(2, None, vec![]),
        ],
    );
    let (doc, warnings) = super::cdr::import(&bytes).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let fills: Vec<_> = paths(&doc).iter().flat_map(pattern_fills).collect();
    // Bottom to top.
    let [large, turned, moved] = fills.as_slice() else { panic!("{fills:?}") };
    assert_eq!([&turned.0, &large.0], [&moved.0; 2]);
    // Each fill's first tile, twice as large on the last shape.
    let tile = doc.pattern(&moved.0).unwrap().tile;
    for (fill, at) in [(moved, [406.0, 328.0, 442.0, 346.0]), (turned, [226.0, 378.0, 262.0, 396.0]), (large, [306.0, 360.0, 378.0, 396.0])] {
        let first = fill.1.transform_rect_bbox(tile);
        let got = [first.x0, first.y0, first.x1, first.y1];
        for (a, b) in got.iter().zip(at) {
            assert!((a - b).abs() < 1e-2, "{got:?} is not {at:?}");
        }
    }
    assert_eq!((doc.patterns.len(), doc.images.len()), (1, 1));
    // Placed in another document, the art brings its swatches and the image along.
    let mut s = Session::new();
    s.execute("file.new", &json!({"width":100,"height":100})).unwrap();
    s.execute("file.place", &json!({"name":"art.cdr", "dataBase64":vectorcraft_format::base64_encode(&bytes)})).unwrap();
    let placed = &s.doc().unwrap().doc;
    let used: Vec<_> = paths(placed).iter().flat_map(pattern_fills).collect();
    assert_eq!(used.len(), 3);
    for (name, _) in &used {
        assert!(placed.pattern(name).is_some(), "{name}");
    }
}

/// A container filled with tiles keeps them on its clipping path; one whose outline is behind its
/// fill has them there only, not on the shape that holds the outline.
#[test]
fn a_container_filled_with_tiles_keeps_them_on_its_clipping_path() {
    let v = V(1300);
    let black = synth::color(2, [0, 0, 0, 100]);
    // Line type 0x12 puts the outline behind the fill.
    let outlines = list(b"otlt", vec![chunk(b"outl", v.outline(2, synth::Pen { line_type: 0x12, width: 4.0, cap: 0, join: 0 }, &black, &[]))]);
    for behind in [false, true] {
        let mut extra = vec![synth::container(5)];
        if behind {
            extra.push((10, 2u32.to_le_bytes().to_vec()));
        }
        let pictures = vec![two_color_picture(), synth::clpt(vec![(5, vec![filled_square(0, None, vec![])])]), outlines.clone()];
        let bytes = tiled_drawing(vec![v.tiles(1, TILE, magenta_and_red())], pictures, vec![filled_square(1, None, extra)]);
        let (doc, warnings) = super::cdr::import(&bytes).unwrap();
        assert!(!warnings.iter().any(|w| w.starts_with(FILLS_LEFT_OUT)), "{warnings:?}");
        let art = paths(&doc);
        assert_eq!(art.len(), if behind { 3 } else { 2 }, "{art:?}");
        for n in &art {
            let clips = matches!(n.kind, NodeKind::Path { clipping: true, .. });
            assert_eq!(pattern_fills(n).len(), usize::from(clips), "behind {behind}: {n:?}");
        }
    }
}

/// Tiles far too small for their shape are left out with the warning that names fills, and tiles
/// the file moves along by rows open as plain tiles with it.
#[test]
fn tiles_past_a_limit_are_left_out_and_shifted_ones_open_plain() {
    let v = V(1300);
    let sized = |size| synth::Tile { size, ..TILE };
    // Tiles under 0.01 points, then more than 10,000,000 tiles of 0.0116 points.
    for (tile, fills) in [(sized([1, 1]), 0), (sized([41, 41]), 0), (synth::Tile { stagger: 50, ..TILE }, 1)] {
        let bytes = tiled_drawing(vec![v.tiles(1, tile, magenta_and_red())], vec![two_color_picture()], vec![filled_square(1, None, vec![])]);
        let (doc, warnings) = super::cdr::import(&bytes).unwrap();
        let [square] = paths(&doc).try_into().unwrap_or_else(|p| panic!("{p:?}"));
        assert_eq!(pattern_fills(&square).len(), fills, "{tile:?}");
        assert_eq!(doc.patterns.len(), fills, "{tile:?}");
        let [w] = warnings.as_slice() else { panic!("{warnings:?}") };
        assert!(w.starts_with(FILLS_LEFT_OUT), "{w}");
    }
}

/// A uniform transparency, a winding flag and hidden and locked flags of a drawing of version 16
/// open as the object's opacity, blend mode and fill rule and as hidden and locked nodes, without
/// a warning.
#[test]
fn transparency_winding_and_flags_open_on_the_art() {
    let v = V(1600);
    let args = vec![(30, v.rect(10.0, 10.0, 0.0)), synth::transparency(40.0, 29), (14001, vec![1, 0, 0, 0])];
    let object = synth::flagged(synth::object(v, 1, &args, None), [0x10, 0, 0, 8]);
    let layers = vec![
        synth::layer(v, [0, 0, 0, 0x98], "Shown", vec![object]),
        synth::layer(v, [0, 1, 0, 0x98], "Hidden", vec![synth::object(v, 1, &args[..1], None)]),
    ];
    let file = synth::file_of(1600, vec![synth::page(false, layers)]);
    let (doc, warnings) = super::cdr::import(&file).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    // Bottom to top: "Hidden", then "Shown".
    let states: Vec<(String, bool)> = doc.layers.iter().map(|l| (l.name.clone().unwrap_or_default(), l.visible)).collect();
    assert_eq!(states, [("Hidden".to_string(), false), ("Shown".to_string(), true)]);
    let shown = doc.layers[1].children().unwrap();
    let [n] = shown.as_slice() else { panic!("{shown:?}") };
    assert!(matches!(n.kind, NodeKind::Path { rule: vectorcraft_doc::geom::FillRule::NonZero, .. }), "{:?}", n.kind);
    assert!((n.opacity - 0.6).abs() < 1e-6 && n.blend == vectorcraft_color::BlendMode::Overlay, "{} {:?}", n.opacity, n.blend);
    assert!(n.locked && n.visible);
}

/// A uniform transparency of a drawing of versions 7 to 12, whose record has a layout of its own,
/// opens as the object's opacity and blend mode, without a warning.
#[test]
fn transparency_of_drawings_before_version_13_opens_on_the_art() {
    for version in [700, 1200] {
        let v = V(version);
        let args = vec![(30, v.rect(10.0, 10.0, 0.0)), synth::transparency_of(v, 40.0, 29, 0)];
        let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![synth::object(v, 1, &args, None)])]);
        let (doc, warnings) = super::cdr::import(&synth::file_of(version, vec![page])).unwrap();
        assert!(warnings.is_empty(), "{version}: {warnings:?}");
        let art = doc.layers[0].children().unwrap();
        let [n] = art.as_slice() else { panic!("{version}: {art:?}") };
        assert!((n.opacity - 0.6).abs() < 1e-6 && n.blend == vectorcraft_color::BlendMode::Overlay, "{version}: {} {:?}", n.opacity, n.blend);
    }
}

/// A drawing whose open left things out is not written over unasked: the file stays as it was
/// until the write says `acknowledgeLoss`.
#[test]
fn a_drawing_the_open_left_things_out_of_is_not_written_over_unasked() {
    let d = std::env::temp_dir().join(format!("vc-cdr-lossy-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let src = d.join("drawing.cdr");
    let original = synth::sample_file(1300, true);
    std::fs::write(&src, &original).unwrap();
    let mut s = Session::new();
    let opened = s.execute("document.open", &json!({ "path": src.to_string_lossy() })).unwrap();
    assert!(opened["warnings"].to_string().contains("CDR blends, drop shadows"), "{opened}");
    let e = s.execute("document.export", &json!({ "path": src.to_string_lossy(), "format": "svg" })).unwrap_err().to_string();
    assert!(e.contains("acknowledgeLoss"), "{e}");
    assert_eq!(std::fs::read(&src).unwrap(), original);
    s.execute("document.export", &json!({ "path": src.to_string_lossy(), "format": "svg", "acknowledgeLoss": true })).unwrap();
    assert_ne!(std::fs::read(&src).unwrap(), original);
    std::fs::remove_dir_all(d).ok();
}

/// A v15 CDR with one red rectangle carrying a linear grayscale transparency (R93): the opaque
/// endpoint is 25 pt across the object, the clear endpoint 75 pt across it.
fn graded_transparency_fixture() -> Vec<u8> {
    fn tagged(out: &mut Vec<u8>, tag: u32, body: &[u8]) {
        out.extend(tag.to_le_bytes());
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
    }
    let v = V(1500);
    let mut ramp = vec![0; 42];
    ramp[0] = 1;
    ramp[38] = 50;
    ramp[40..42].copy_from_slice(&2u16.to_le_bytes());
    for (offset, color) in [(0u16, synth::color(9, [255, 0, 0, 0])), (100, synth::color(9, [0, 0, 0, 0]))] {
        ramp.extend([1]);
        ramp.extend(12u32.to_le_bytes());
        ramp.extend(color);
        ramp.extend([7]);
        ramp.extend(16u32.to_le_bytes());
        ramp.extend([0; 21]);
        ramp.extend(offset.to_le_bytes());
    }
    let mut mask_fill = 2u16.to_le_bytes().to_vec();
    tagged(&mut mask_fill, 1300, &ramp);
    mask_fill.extend([0; 8]);
    let mut mask_fill_record = 2u32.to_le_bytes().to_vec();
    tagged(&mut mask_fill_record, 1300, &mask_fill);

    let mut body = vec![0u8; 117];
    body[0] = 5;
    body[9..13].copy_from_slice(&1u32.to_le_bytes());
    body[29..33].copy_from_slice(&1u32.to_le_bytes());
    body[37..39].copy_from_slice(&1u16.to_le_bytes());
    body[41..49].copy_from_slice(&[v.coord(25.0), v.coord(30.0)].concat());
    body[49..57].copy_from_slice(&[v.coord(75.0), v.coord(30.0)].concat());
    body[57..61].copy_from_slice(&125u32.to_le_bytes());
    body[61..69].copy_from_slice(&0f64.to_le_bytes());
    body[69..77].copy_from_slice(&100f64.to_le_bytes());
    body[81..85].copy_from_slice(&2u32.to_le_bytes());
    body[105..109].copy_from_slice(&2u32.to_le_bytes());
    let mut arg = Vec::new();
    tagged(&mut arg, 1300, &body);
    let args = vec![(20, 1u32.to_le_bytes().to_vec()), (30, v.rect(100.0, 60.0, 0.0)), (8000, arg)];
    let object = synth::object(v, 1, &args, None);
    let doc = list(b"doc ", vec![list(b"filt", vec![chunk(b"fild", v.fill(1, &synth::color(5, [255, 0, 0, 0]))), chunk(b"fild", mask_fill_record)])]);
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![object])]);
    synth::file_of(1500, vec![doc, page])
}

fn masked_node(doc: &vectorcraft_doc::Document) -> Node {
    paths(doc).into_iter().find(|n| n.extras().mask.is_some()).expect("a node with an opacity mask")
}

#[test]
fn a_cdr_graded_transparency_keeps_an_editable_opacity_mask_through_open_place_and_render() {
    use vectorcraft_color::{Color, GradientKind};
    let file = graded_transparency_fixture();
    let mut s = Session::new();
    let opened = open_bytes(&mut s, "mask.cdr", &file, None).unwrap();
    assert!(opened["warnings"].as_array().is_none_or(|w| w.is_empty()), "{opened}");
    let doc = &s.doc().unwrap().doc;
    let art = paths(doc);
    let [shape] = art.as_slice() else { panic!("expected one shape") };
    assert_eq!(shape.opacity, 1.0, "graded transparency is not a uniform opacity");
    let mask = shape.extras().mask.as_ref().expect("a graded object opacity mask");
    let paint = fountain_paint(&mask.art);
    assert_eq!(paint.gradient.kind, GradientKind::Linear);
    let stops: Vec<_> = paint.gradient.stops.iter().map(|stop| (stop.offset, stop.color)).collect();
    assert_eq!(stops, [(0.0, Color::rgb(1.0, 1.0, 1.0)), (1.0, Color::rgb(0.0, 0.0, 0.0))]);
    let geom = paint.geom.expect("mask placement");
    let bounds = match &shape.kind {
        NodeKind::Path { path, .. } => path.bounds().unwrap(),
        _ => panic!("expected a path"),
    };
    // The endpoints are in the object's own space and follow the page map and shape matrix.
    assert!((geom.start.x - (bounds.x0 + 25.0)).abs() < 0.01 && (geom.end.x - (bounds.x0 + 75.0)).abs() < 0.01, "{geom:?}");
    assert!((geom.start.y - bounds.center().y).abs() < 0.01 && (geom.end.y - bounds.center().y).abs() < 0.01, "{geom:?}");

    let saved = vectorcraft_format::save_with(doc, &vectorcraft_format::SaveOptions::for_doc(doc)).unwrap();
    let reopened = vectorcraft_format::load(&saved).unwrap();
    let after = masked_node(&reopened);
    let saved_mask = after.extras().mask.as_ref().unwrap();
    assert_eq!(fountain_paint(&saved_mask.art).gradient, paint.gradient);
    assert_eq!(fountain_paint(&saved_mask.art).geom, paint.geom);
    let render = vectorcraft_render::Renderer::new().render_region(&reopened, bounds, 1.0, false);
    let rgba = render.to_straight();
    let alpha = |x: usize| rgba[(30 * render.width as usize + x) * 4 + 3];
    assert!(alpha(10) > 235 && (95..=160).contains(&alpha(50)) && alpha(90) < 20, "{} {} {}", alpha(10), alpha(50), alpha(90));

    s.execute("file.new", &json!({"width":160,"height":100})).unwrap();
    s.execute("file.place", &json!({"name":"mask.cdr","dataBase64":vectorcraft_format::base64_encode(&file)})).unwrap();
    let placed = masked_node(&s.doc().unwrap().doc);
    let placed_mask = placed.extras().mask.as_ref().unwrap();
    assert_eq!(fountain_paint(&placed_mask.art).gradient, paint.gradient);
    let placed_geom = fountain_paint(&placed_mask.art).geom.expect("placed mask placement");
    let original_geom = paint.geom.expect("original mask placement");
    assert!((placed_geom.end.x - placed_geom.start.x - (original_geom.end.x - original_geom.start.x)).abs() < 0.01);
    assert!((placed_geom.end.y - placed_geom.start.y - (original_geom.end.y - original_geom.start.y)).abs() < 0.01);
}

/// A version 13 CDR with one red rectangle carrying a linear grayscale transparency: the opaque
/// endpoint is 25 pt across the object and the clear endpoint 75 pt across it. Its grayscale
/// fountain and the object's fill use the legacy 24-byte stop layout (R94).
fn graded_transparency_fixture_v13() -> Vec<u8> {
    fn tagged(out: &mut Vec<u8>, tag: u32, body: &[u8]) {
        out.extend(tag.to_le_bytes());
        out.extend((body.len() as u32).to_le_bytes());
        out.extend(body);
    }
    fn ramp13(kind: u8, stops: &[(u16, [u8; 12])]) -> Vec<u8> {
        let mut body = vec![0; 42];
        body[0] = kind;
        body[38] = 50;
        body[40..42].copy_from_slice(&(stops.len() as u16).to_le_bytes());
        for (offset, color) in stops {
            body.push(1);
            body.extend(12u32.to_le_bytes());
            body.extend(color);
            body.extend([0; 5]);
            body.extend(offset.to_le_bytes());
        }
        body.extend([0; 8]);
        body
    }
    fn record13(id: u32, body: &[u8]) -> Vec<u8> {
        let mut outer = 2u16.to_le_bytes().to_vec();
        tagged(&mut outer, 1300, body);
        outer.extend([0; 8]);
        let mut out = id.to_le_bytes().to_vec();
        tagged(&mut out, 1300, &outer);
        out
    }
    let v = V(1300);
    let grays = [(0u16, synth::color(9, [255, 0, 0, 0])), (100, synth::color(9, [0, 0, 0, 0]))];
    let colors = [(0u16, synth::color(5, [255, 0, 0, 0])), (100, synth::color(5, [0, 0, 255, 0]))];
    let ramp = record13(2, &ramp13(1, &grays));
    let own = record13(1, &ramp13(1, &colors));
    let mut body = vec![0u8; 117];
    body[0] = 5;
    body[9..13].copy_from_slice(&1u32.to_le_bytes());
    body[29..33].copy_from_slice(&1u32.to_le_bytes());
    body[37..39].copy_from_slice(&1u16.to_le_bytes());
    body[41..49].copy_from_slice(&[v.coord(25.0), v.coord(30.0)].concat());
    body[49..57].copy_from_slice(&[v.coord(75.0), v.coord(30.0)].concat());
    body[61..69].copy_from_slice(&0f64.to_le_bytes());
    body[69..77].copy_from_slice(&100f64.to_le_bytes());
    body[81..85].copy_from_slice(&2u32.to_le_bytes());
    body[105..109].copy_from_slice(&2u32.to_le_bytes());
    let mut arg = Vec::new();
    tagged(&mut arg, 1300, &body);
    let args = vec![(20, 1u32.to_le_bytes().to_vec()), (30, v.rect(100.0, 60.0, 0.0)), (8000, arg)];
    let object = synth::object(v, 1, &args, None);
    let doc = list(b"doc ", vec![list(b"filt", vec![chunk(b"fild", own), chunk(b"fild", ramp)])]);
    let page = synth::page(false, vec![synth::layer(v, [0, 0, 0, 0x98], "L", vec![object])]);
    synth::file_of(1300, vec![doc, page])
}

#[test]
fn a_version_13_graded_transparency_keeps_an_editable_opacity_mask_through_open_and_render() {
    use vectorcraft_color::{Color, GradientKind};
    let file = graded_transparency_fixture_v13();
    let mut s = Session::new();
    let opened = open_bytes(&mut s, "mask13.cdr", &file, None).unwrap();
    assert!(opened["warnings"].as_array().is_none_or(|w| w.is_empty()), "{opened}");
    let doc = &s.doc().unwrap().doc;
    let art = paths(doc);
    let [shape] = art.as_slice() else { panic!("expected one shape") };
    let mask = shape.extras().mask.as_ref().expect("a graded object opacity mask");
    let paint = fountain_paint(&mask.art);
    assert_eq!(paint.gradient.kind, GradientKind::Linear);
    let stops: Vec<_> = paint.gradient.stops.iter().map(|stop| (stop.offset, stop.color)).collect();
    assert_eq!(stops, [(0.0, Color::rgb(1.0, 1.0, 1.0)), (1.0, Color::rgb(0.0, 0.0, 0.0))]);
    let bounds = match &shape.kind {
        NodeKind::Path { path, .. } => path.bounds().unwrap(),
        _ => panic!("expected a path"),
    };
    let geom = paint.geom.expect("mask placement");
    assert!((geom.start.x - (bounds.x0 + 25.0)).abs() < 0.01 && (geom.end.x - (bounds.x0 + 75.0)).abs() < 0.01, "{geom:?}");
    assert!((geom.start.y - bounds.center().y).abs() < 0.01 && (geom.end.y - bounds.center().y).abs() < 0.01, "{geom:?}");
    let render = vectorcraft_render::Renderer::new().render_region(doc, bounds, 1.0, false);
    let rgba = render.to_straight();
    let alpha = |x: usize| rgba[(30 * render.width as usize + x) * 4 + 3];
    assert!(alpha(10) > 235 && (95..=160).contains(&alpha(50)) && alpha(90) < 20, "{} {} {}", alpha(10), alpha(50), alpha(90));
}

#[test]
fn other_versions_and_damaged_drawings_say_why() {
    let mut s = Session::new();
    // A RIFF file that names version 2: files of versions 1 and 2 are not RIFF files.
    let e = open_bytes(&mut s, "old.cdr", &synth::riff(200, &[]), None).unwrap_err().to_string();
    assert!(e.contains("can't be read (RIFF files of versions before 3 are not read)"), "{e}");
    let e = open_bytes(&mut s, "new.cdr", &synth::riff(2800, &[]), None).unwrap_err().to_string();
    assert!(e.contains("CDR 28 drawings can't be opened: VectorCraft reads versions 1 to 27"), "{e}");
    // A file that starts like one of version 1 or 2 but whose offsets don't fit it.
    let e = open_bytes(&mut s, "odd.cdr", b"WLe\0 and no more", None).unwrap_err().to_string();
    assert!(e.contains("can't be read (not a CDR drawing)"), "{e}");
    // A package cut short, and one whose drawing is encrypted (flag bit 0 of its directory entry).
    let package = synth::sample_file(1400, false);
    let e = open_bytes(&mut s, "cut.cdr", &package[..package.len() / 2], None).unwrap_err().to_string();
    assert!(e.contains("can't be read (damaged package directory)"), "{e}");
    let mut encrypted = package.clone();
    let dir = package.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    encrypted[dir + 8] |= 1;
    let e = open_bytes(&mut s, "locked.cdr", &encrypted, None).unwrap_err().to_string();
    assert!(e.contains("can't be read (encrypted packages are not read)"), "{e}");
    let mut big = synth::riff(1100, &[]);
    big[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    // A declared size past the end keeps what the file holds.
    assert!(open_bytes(&mut s, "cut.cdr", &big, None).is_ok());
}
