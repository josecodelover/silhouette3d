#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Silhouette3D : à partir de la photo d'un objet plat posé sur une feuille blanche, recrée l'objet
//! en 3D (son contour et ses trous, extrudés de l'épaisseur voulue).

mod app;
mod mesh;
mod pipeline;
mod render3d;
mod vision;

use image::{ImageDecoder, ImageReader, RgbImage};
use std::path::Path;

/// Charge une photo en tenant compte de l'orientation EXIF et la limite à 4000 px.
pub fn load_photo(path: &Path) -> Result<RgbImage, String> {
    let mut dec = ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|e| e.to_string())?;
    let orient = dec.orientation().map_err(|e| e.to_string())?;
    let mut img = image::DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
    img.apply_orientation(orient);
    if img.width().max(img.height()) > 4000 {
        img = img.resize(4000, 4000, image::imageops::FilterType::Triangle);
    }
    Ok(img.to_rgb8())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(windows)]
    if args.len() > 1 {
        // Application fenêtrée : on se rattache à la console appelante pour afficher les messages.
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
        }
    }
    if args.len() > 1 && args[1] == "--cli" {
        if let Err(e) = cli(&args[2..]) {
            eprintln!("Erreur : {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.len() > 2 && args[1] == "--demo" {
        demo_photo(Path::new(&args[2]));
        return;
    }
    // Photo passée en argument (« Ouvrir avec… » ou glisser sur l'exe).
    let initial = args.get(1).filter(|a| !a.starts_with("--")).map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 860.0])
            .with_title("Silhouette3D — recréer un objet plat à partir d'une photo"),
        ..Default::default()
    };
    eframe::run_native("Silhouette3D", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, initial))))).unwrap();
}

/// Mode ligne de commande :
/// silhouette3d --cli photo.jpg sortie.stl [--epaisseur N] [--objet N=ep] [--correction ±N] [--echelle F] [--pleins] [--seuil] [--separes] [--papier a4|a3|a5|letter|legal]
fn cli(args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("usage : silhouette3d --cli photo.jpg sortie.stl [--epaisseur N] [--objet N=ep] [--correction ±N] [--echelle F] [--pleins] [--seuil] [--separes] [--papier a4|a3|a5|letter|legal]".into());
    }
    let mut s = pipeline::Settings::default();
    let mut obj_thick: Vec<(usize, f64)> = Vec::new();
    let mut separate = false;
    let mut i = 2;
    while i < args.len() {
        let next = |i: usize| args.get(i + 1).ok_or(format!("valeur manquante après {}", args[i]));
        match args[i].as_str() {
            "--epaisseur" => { s.thickness = next(i)?.replace(',', ".").parse().map_err(|_| "épaisseur invalide")?; i += 1; }
            "--correction" => { s.offset_mm = next(i)?.replace(',', ".").parse().map_err(|_| "correction invalide")?; i += 1; }
            "--echelle" => { s.scale = next(i)?.replace(',', ".").parse().map_err(|_| "échelle invalide")?; i += 1; }
            "--pleins" => s.seg.fill_holes = true,
            "--seuil" => s.seg.edges = false,
            "--separes" => separate = true,
            "--objet" => {
                let v = next(i)?;
                let (n, d) = v.split_once('=').ok_or("--objet attend N=épaisseur, ex. 2=5")?;
                obj_thick.push((
                    n.parse().map_err(|_| "numéro d'objet invalide")?,
                    d.replace(',', ".").parse().map_err(|_| "épaisseur invalide")?,
                ));
                i += 1;
            }
            "--papier" => {
                let v = next(i)?.to_lowercase();
                s.paper = match v.as_str() {
                    "a4" => pipeline::PAPERS[0],
                    "a3" => pipeline::PAPERS[1],
                    "a5" => pipeline::PAPERS[2],
                    "letter" => pipeline::PAPERS[3],
                    "legal" => pipeline::PAPERS[4],
                    _ => return Err(format!("papier inconnu : {v}")),
                };
                i += 1;
            }
            o => return Err(format!("option inconnue : {o}")),
        }
        i += 1;
    }
    let t = std::time::Instant::now();
    let photo = load_photo(Path::new(&args[0]))?;
    let mut p = pipeline::Project::new(photo);
    println!("Coins de la feuille : {:?}", p.corners.map(|c| [c[0].round(), c[1].round()]));
    if p.sheet_cropped() {
        println!("ATTENTION : la feuille semble coupée par le cadrage, l'échelle peut être fausse.");
    }
    p.update(&s);
    for (n, d) in obj_thick {
        let o = p.seg.as_ref().unwrap().objects.get(n.wrapping_sub(1)).cloned().ok_or(format!("objet {n} inexistant"))?;
        p.set_thick(o.label, o.sample_mm, Some(d), s.ppm);
    }
    p.update(&s);
    let pieces = p.pieces.as_ref().unwrap().as_ref().map_err(|e| e.clone())?;
    let seg = p.seg.as_ref().unwrap();
    println!("{} objet(s) détecté(s) :", seg.objects.len());
    for (k, o) in seg.objects.iter().enumerate() {
        let pc = p.piece_of(o.label).and_then(|r| pieces.pieces.iter().find(|pc| pc.ring == r));
        match pc {
            Some(pc) => println!(
                "  {}. {:.1} × {:.1} mm, épaisseur {:.1} mm, {} trou(s)",
                k + 1,
                pc.dims[0],
                pc.dims[1],
                pc.thick,
                pc.holes
            ),
            None => println!("  {}. (pas de pièce)", k + 1),
        }
    }
    let out = Path::new(&args[1]);
    if separate {
        let stem = out.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        for (k, pc) in pieces.pieces.iter().enumerate() {
            let f = out.with_file_name(format!("{stem}_{}.stl", k + 1));
            mesh::write_stl(&f, &pc.tris).map_err(|e| e.to_string())?;
        }
    } else {
        mesh::write_stl(out, &pieces.all_tris()).map_err(|e| e.to_string())?;
    }
    mesh::write_svg(&out.with_extension("svg"), pieces).map_err(|e| e.to_string())?;
    // Image de contrôle : feuille redressée + contours.
    let mut dbg = p.rectified.clone().unwrap();
    let o = p.outline.as_ref().unwrap();
    for (ri, r) in o.rings.iter().enumerate() {
        let col = if o.is_hole[ri] { image::Rgb([255, 160, 0]) } else { image::Rgb([255, 0, 0]) };
        for k in 0..r.len() {
            let a = r[k];
            let b = r[(k + 1) % r.len()];
            let f = |q: vision::P2| ((q[0] * s.ppm) as f32, ((o.sheet_h_mm - q[1]) * s.ppm) as f32);
            imageproc::drawing::draw_line_segment_mut(&mut dbg, f(a), f(b), col);
        }
    }
    dbg.save(out.with_extension("controle.png")).map_err(|e| e.to_string())?;
    let px = render3d::render(&pieces.all_tris(), 1200, 800, -0.6, 0.9, false);
    image::RgbaImage::from_raw(1200, 800, px)
        .unwrap()
        .save(out.with_extension("apercu.png"))
        .map_err(|e| e.to_string())?;
    let n: usize = pieces.pieces.iter().map(|p| p.tris.len()).sum();
    println!("{} — {} triangles — {} ms", pieces.info, n, t.elapsed().as_millis());
    println!("Écrit : {} (+ .svg, .controle.png, .apercu.png)", out.display());
    Ok(())
}

/// Génère une photo de test synthétique : feuille A4 en perspective avec quelques objets.
fn demo_photo(path: &Path) {
    use imageproc::drawing::{draw_filled_circle_mut, draw_filled_rect_mut, draw_polygon_mut};
    use imageproc::point::Point;
    use imageproc::rect::Rect;
    let k = 6.0f32; // px/mm sur la feuille
    let (sw, sh) = ((297.0 * k) as u32, (210.0 * k) as u32);
    let mut sheet = RgbImage::from_pixel(sw, sh, image::Rgb([245, 243, 238]));
    let px = |v: f32| (v * k) as i32;
    let dark = image::Rgb([60, 60, 65]);
    let paper = image::Rgb([245, 243, 238]);
    // Équerre de fixation 80 × 50 mm, deux trous de Ø 8 mm.
    draw_filled_rect_mut(&mut sheet, Rect::at(px(30.0), px(30.0)).of_size((80.0 * k) as u32, (50.0 * k) as u32), dark);
    draw_filled_circle_mut(&mut sheet, (px(50.0), px(55.0)), px(4.0), paper);
    draw_filled_circle_mut(&mut sheet, (px(90.0), px(55.0)), px(4.0), paper);
    // Rondelle Ø 40 / Ø 16.
    draw_filled_circle_mut(&mut sheet, (px(170.0), px(60.0)), px(20.0), image::Rgb([150, 120, 70]));
    draw_filled_circle_mut(&mut sheet, (px(170.0), px(60.0)), px(8.0), paper);
    // Étoile jaune (objet clair coloré).
    let star: Vec<Point<i32>> = (0..10)
        .map(|i| {
            let a = std::f32::consts::PI * i as f32 / 5.0 - std::f32::consts::FRAC_PI_2;
            let r = if i % 2 == 0 { 35.0 } else { 15.0 };
            Point::new(px(240.0 + r * a.cos()), px(140.0 + r * a.sin()))
        })
        .collect();
    draw_polygon_mut(&mut sheet, &star, image::Rgb([235, 200, 40]));
    // Plaque en L avec une fente.
    draw_polygon_mut(
        &mut sheet,
        &[Point::new(px(40.0), px(110.0)), Point::new(px(150.0), px(110.0)), Point::new(px(150.0), px(135.0)), Point::new(px(70.0), px(135.0)), Point::new(px(70.0), px(185.0)), Point::new(px(40.0), px(185.0))],
        dark,
    );
    draw_filled_rect_mut(&mut sheet, Rect::at(px(85.0), px(118.0)).of_size((50.0 * k) as u32, (8.0 * k) as u32), paper);

    let (w, h) = (3000u32, 2200u32);
    let mut photo = RgbImage::from_fn(w, h, |x, y| {
        let n = ((x.wrapping_mul(7919) ^ y.wrapping_mul(104729)) % 23) as u8;
        image::Rgb([70 + n, 55 + n, 45 + n])
    });
    let to = [(420.0, 380.0), (2620.0, 300.0), (2780.0, 1900.0), (300.0, 1960.0)];
    let from = [(0.0, 0.0), (sw as f32, 0.0), (sw as f32, sh as f32), (0.0, sh as f32)];
    let proj = imageproc::geometric_transformations::Projection::from_control_points(from, to).unwrap();
    let inv = proj.invert();
    for y in 0..h {
        for x in 0..w {
            let (u, v) = inv * (x as f32, y as f32);
            if u >= 0.0 && v >= 0.0 && u < sw as f32 - 1.0 && v < sh as f32 - 1.0 {
                // léger dégradé d'éclairage
                let shade = 0.85 + 0.15 * (u / sw as f32);
                let c = sheet.get_pixel(u as u32, v as u32);
                photo.put_pixel(x, y, image::Rgb([(c[0] as f32 * shade) as u8, (c[1] as f32 * shade) as u8, (c[2] as f32 * shade) as u8]));
            }
        }
    }
    photo.save(path).unwrap();
    println!("Photo de test écrite : {}", path.display());
}
