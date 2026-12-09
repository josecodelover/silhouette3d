//! Enchaînement des étapes avec mise en cache : on ne recalcule que ce qui a changé.

use crate::mesh::{Pieces, build_pieces};
use crate::vision::{self, BrushStroke, Outline, P2, SegParams, Segmentation};
use image::RgbImage;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub name: &'static str,
    pub long: f64,
    pub short: f64,
}

pub const PAPERS: [Paper; 5] = [
    Paper { name: "A4 (297 × 210)", long: 297.0, short: 210.0 },
    Paper { name: "A3 (420 × 297)", long: 420.0, short: 297.0 },
    Paper { name: "A5 (210 × 148)", long: 210.0, short: 148.0 },
    Paper { name: "Letter US (279,4 × 215,9)", long: 279.4, short: 215.9 },
    Paper { name: "Legal US (355,6 × 215,9)", long: 355.6, short: 215.9 },
];

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub paper: Paper,
    /// Résolution de travail (pixels par mm).
    pub ppm: f64,
    pub seg: SegParams,
    /// Correction de taille (mm) : > 0 agrandit la pièce, < 0 la rétrécit (trous inclus).
    pub offset_mm: f64,
    pub simplify_mm: f64,
    pub smooth: usize,
    /// Épaisseur par défaut des pièces (mm).
    pub thickness: f64,
    /// Facteur d'échelle issu de l'étalonnage par une cote mesurée (1 = pas de correction).
    pub scale: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            paper: PAPERS[0],
            ppm: 8.0,
            seg: SegParams::default(),
            offset_mm: 0.0,
            simplify_mm: 0.1,
            smooth: 1,
            thickness: 3.0,
            scale: 1.0,
        }
    }
}

pub struct Project {
    pub photo: RgbImage,
    pub corners: [P2; 4],
    /// Points (mm, repère feuille) désignant les objets à ignorer.
    pub excluded_pts: Vec<P2>,
    /// Épaisseurs propres à certains objets : (point sur l'objet en mm, épaisseur en mm).
    pub thick_pts: Vec<(P2, f64)>,
    /// Retouches manuelles du masque des objets, dans l'ordre (la dernière l'emporte).
    pub strokes: Vec<BrushStroke>,

    pub rectified: Option<RgbImage>,
    /// Masque des objets avant retouches (cache).
    raw_mask: Option<Vec<bool>>,
    pub seg: Option<Segmentation>,
    pub excluded_labels: Vec<u32>,
    pub outline: Option<Outline>,
    pub pieces: Option<Result<Pieces, String>>,
    keys: [String; 5],
}

impl Project {
    /// Vrai si les coins de la feuille sont collés aux bords de la photo :
    /// la feuille est probablement coupée et l'échelle douteuse.
    pub fn sheet_cropped(&self) -> bool {
        let (w, h) = (self.photo.width() as f64, self.photo.height() as f64);
        let near = |c: P2| c[0] < 6.0 || c[1] < 6.0 || c[0] > w - 7.0 || c[1] > h - 7.0;
        self.corners.iter().filter(|c| near(**c)).count() >= 3
    }

    pub fn new(photo: RgbImage) -> Self {
        let corners = vision::detect_paper(&photo).unwrap_or_else(|| {
            let (w, h) = (photo.width() as f64, photo.height() as f64);
            vision::order_corners([[w * 0.1, h * 0.1], [w * 0.9, h * 0.1], [w * 0.9, h * 0.9], [w * 0.1, h * 0.9]])
        });
        Self {
            photo,
            corners,
            excluded_pts: Vec::new(),
            thick_pts: Vec::new(),
            strokes: Vec::new(),
            rectified: None,
            raw_mask: None,
            seg: None,
            excluded_labels: Vec::new(),
            outline: None,
            pieces: None,
            keys: Default::default(),
        }
    }

    /// Met à jour les étapes nécessaires. Retourne vrai si quelque chose a changé.
    pub fn update(&mut self, s: &Settings) -> bool {
        let mut changed = false;
        let k0 = format!("{:?}{:?}{}", self.corners, s.paper, s.ppm);
        if k0 != self.keys[0] || self.rectified.is_none() {
            self.rectified = Some(vision::rectify(&self.photo, &self.corners, s.paper.long, s.paper.short, s.ppm));
            self.keys[0] = k0.clone();
            changed = true;
        }
        let k1 = format!("{k0}{:?}", s.seg);
        if k1 != self.keys[1] || changed {
            self.raw_mask = Some(vision::segment_mask(self.rectified.as_ref().unwrap(), s.ppm, &s.seg));
            self.keys[1] = k1.clone();
            changed = true;
        }
        let k1 = format!("{k1}{:?}", self.strokes);
        if k1 != self.keys[4] || changed {
            let img = self.rectified.as_ref().unwrap();
            let (w, h) = (img.width() as usize, img.height() as usize);
            let mut mask = self.raw_mask.clone().unwrap();
            vision::apply_strokes(&mut mask, w, h, s.ppm, &self.strokes, s.seg.fill_holes);
            self.seg = Some(vision::label_objects(&mask, w, h, s.ppm, s.seg.min_area_mm2));
            self.keys[4] = k1.clone();
            changed = true;
        }
        let k2 = format!("{k1}{}{}{}{:?}{:?}{}", s.offset_mm, s.simplify_mm, s.smooth, self.excluded_pts, self.thick_pts, s.thickness);
        if k2 != self.keys[2] || changed {
            let seg = self.seg.as_ref().unwrap();
            self.excluded_labels = self
                .excluded_pts
                .iter()
                .filter_map(|p| self.label_at(*p, s.ppm))
                .collect();
            // Correction de taille : pixels entiers sur le masque (gère les trous qui se ferment),
            // le reste en décalant les contours. Les contours passent par le centre des pixels
            // de bord : en mode seuil le vrai bord est un demi-pixel plus loin ; en mode bords,
            // le pixel de bord est lui-même sur l'arête.
            let half = if s.seg.edges { 0.0 } else { 0.5 };
            let total = s.offset_mm * s.ppm + half;
            let px = total.trunc() as i32;
            let mask = vision::object_mask(seg, &self.excluded_labels, px);
            let grow = (total - px as f64) / s.ppm;
            let mut o = vision::extract_outline(&mask, seg.w, seg.h, s.ppm, s.simplify_mm, s.smooth, grow);
            self.assign_thickness(&mut o, s);
            self.outline = Some(o);
            self.keys[2] = k2.clone();
            changed = true;
        }
        let k3 = format!("{k2}{}", s.scale);
        if k3 != self.keys[3] || changed {
            self.pieces = Some(build_pieces(self.outline.as_ref().unwrap(), s.thickness, s.scale));
            self.keys[3] = k3;
            changed = true;
        }
        changed
    }

    /// Épaisseur propre de l'objet portant cette étiquette, s'il en a une.
    pub fn custom_thick(&self, label: u32, ppm: f64) -> Option<f64> {
        self.thick_pts.iter().find(|(q, _)| self.label_at(*q, ppm) == Some(label)).map(|e| e.1)
    }

    /// Fixe (Some) ou retire (None) l'épaisseur propre d'un objet.
    pub fn set_thick(&mut self, label: u32, at: P2, t: Option<f64>, ppm: f64) {
        let labels: Vec<Option<u32>> = self.thick_pts.iter().map(|(q, _)| self.label_at(*q, ppm)).collect();
        let mut it = labels.into_iter();
        self.thick_pts.retain(|_| it.next().flatten() != Some(label));
        if let Some(t) = t {
            self.thick_pts.push((at, t));
        }
    }

    /// Anneau extérieur (pièce) contenant l'objet, s'il existe.
    pub fn piece_of(&self, label: u32) -> Option<usize> {
        let (seg, o) = (self.seg.as_ref()?, self.outline.as_ref()?);
        let obj = seg.objects.iter().find(|ob| ob.label == label)?;
        ring_at(o, [obj.sample_mm[0], o.sheet_h_mm - obj.sample_mm[1]])
    }

    /// Reporte les épaisseurs des objets sur les pièces qui les contiennent.
    /// Une pièce regroupant plusieurs objets (collés) prend la plus grande épaisseur.
    fn assign_thickness(&self, o: &mut Outline, s: &Settings) {
        if self.thick_pts.is_empty() {
            return;
        }
        let seg = self.seg.as_ref().unwrap();
        for obj in &seg.objects {
            if self.excluded_labels.contains(&obj.label) {
                continue;
            }
            let t = self.custom_thick(obj.label, s.ppm).unwrap_or(s.thickness);
            if let Some(i) = ring_at(o, [obj.sample_mm[0], o.sheet_h_mm - obj.sample_mm[1]]) {
                o.thick[i] = Some(o.thick[i].map_or(t, |b: f64| b.max(t)));
            }
        }
    }

    /// Étiquette de l'objet situé au point (mm, repère feuille), en tolérant 3 mm autour.
    pub fn label_at(&self, p: P2, ppm: f64) -> Option<u32> {
        let seg = self.seg.as_ref()?;
        let (cx, cy) = (p[0] * ppm, p[1] * ppm);
        let r = (3.0 * ppm) as i64;
        let mut best: Option<(i64, u32)> = None;
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (cx as i64 + dx, cy as i64 + dy);
                if x < 0 || y < 0 || x >= seg.w as i64 || y >= seg.h as i64 {
                    continue;
                }
                let l = seg.labels[y as usize * seg.w + x as usize];
                let d = dx * dx + dy * dy;
                if l != 0 && best.is_none_or(|b| d < b.0) {
                    best = Some((d, l));
                }
            }
        }
        best.map(|b| b.1)
    }
}

/// Pièce (anneau extérieur) au point q (mm, repère monde) : la plus petite qui le contient,
/// sinon la plus proche à moins de 2 mm (le point peut tomber pile sur le contour).
fn ring_at(o: &Outline, q: P2) -> Option<usize> {
    let outers = (0..o.rings.len()).filter(|&i| !o.is_hole[i]);
    let inside = outers
        .clone()
        .filter(|&i| crate::mesh::point_in(q, &o.rings[i]))
        .min_by(|&a, &b| vision::poly_area(&o.rings[a]).abs().partial_cmp(&vision::poly_area(&o.rings[b]).abs()).unwrap());
    if inside.is_some() {
        return inside;
    }
    let dist = |r: &[P2]| {
        (0..r.len())
            .map(|k| {
                let (a, b) = (r[k], r[(k + 1) % r.len()]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let l2 = dx * dx + dy * dy;
                let t = if l2 > 0.0 { (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                (a[0] + t * dx - q[0]).hypot(a[1] + t * dy - q[1])
            })
            .fold(f64::MAX, f64::min)
    };
    outers
        .map(|i| (i, dist(&o.rings[i])))
        .filter(|(_, d)| *d < 2.0)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(i, _)| i)
}
