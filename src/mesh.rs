//! Extrusion des contours en pièces 3D et exports STL / SVG / DXF.

use crate::vision::{Outline, P2};
use std::io::Write;

pub type Tri = [[f32; 3]; 3];

/// Une pièce : un contour extérieur et ses trous, extrudés.
pub struct Piece {
    /// Indice de l'anneau extérieur dans `Pieces::outline`.
    pub ring: usize,
    pub tris: Vec<Tri>,
    pub thick: f64,
    /// Longueur × largeur du plus petit rectangle englobant (mm).
    pub dims: [f64; 2],
    pub holes: usize,
}

/// Résultat : toutes les pièces, contours à l'échelle finale (origine au coin bas-gauche).
pub struct Pieces {
    pub pieces: Vec<Piece>,
    pub outline: Outline,
    /// Encombrement total (mm).
    pub size: [f64; 3],
    pub info: String,
}

impl Pieces {
    pub fn all_tris(&self) -> Vec<Tri> {
        self.pieces.iter().flat_map(|p| p.tris.iter().copied()).collect()
    }
}

// ---------------------------------------------------------------------------
// Outils géométriques
// ---------------------------------------------------------------------------

fn area(p: &[P2]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let j = (i + 1) % p.len();
        a += p[i][0] * p[j][1] - p[j][0] * p[i][1];
    }
    a * 0.5
}

fn ccw(mut r: Vec<P2>) -> Vec<P2> {
    if area(&r) < 0.0 {
        r.reverse();
    }
    r
}

pub fn point_in(p: P2, r: &[P2]) -> bool {
    let mut inside = false;
    let n = r.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (r[i], r[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

struct MeshBuilder {
    tris: Vec<Tri>,
}

impl MeshBuilder {
    fn tri(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3]) {
        let f = |p: [f64; 3]| [p[0] as f32, p[1] as f32, p[2] as f32];
        self.tris.push([f(a), f(b), f(c)]);
    }

    /// Face horizontale (polygone + trous) à l'altitude z, normale vers le haut ou le bas.
    fn cap(&mut self, outer: &[P2], holes: &[&[P2]], z: f64, up: bool) {
        let mut data: Vec<f64> = Vec::new();
        let mut hole_idx = Vec::new();
        for p in outer {
            data.extend_from_slice(p);
        }
        for h in holes {
            hole_idx.push(data.len() / 2);
            for p in *h {
                data.extend_from_slice(p);
            }
        }
        let Ok(idx) = earcutr::earcut(&data, &hole_idx, 2) else { return };
        let v = |i: usize| [data[2 * i], data[2 * i + 1]];
        for t in idx.chunks_exact(3) {
            let (a, mut b, mut c) = (v(t[0]), v(t[1]), v(t[2]));
            let s = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if (s > 0.0) != up {
                std::mem::swap(&mut b, &mut c);
            }
            self.tri([a[0], a[1], z], [b[0], b[1], z], [c[0], c[1], z]);
        }
    }

    /// Paroi verticale le long d'un anneau CCW. `outward` : normale vers l'extérieur du polygone.
    fn wall(&mut self, ring: &[P2], z0: f64, z1: f64, outward: bool) {
        let n = ring.len();
        for i in 0..n {
            let a = ring[i];
            let b = ring[(i + 1) % n];
            let (a0, a1) = ([a[0], a[1], z0], [a[0], a[1], z1]);
            let (b0, b1) = ([b[0], b[1], z0], [b[0], b[1], z1]);
            if outward {
                self.tri(a0, b0, b1);
                self.tri(a0, b1, a1);
            } else {
                self.tri(a0, b1, b0);
                self.tri(a0, a1, b1);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Construction des pièces
// ---------------------------------------------------------------------------

/// Plus petit rectangle englobant (longueur ≥ largeur), recherche par pas de 0,25°.
pub fn min_rect(r: &[P2]) -> [f64; 2] {
    let mut best = [0.0, 0.0];
    let mut best_a = f64::MAX;
    for k in 0..360 {
        let t = (k as f64 * 0.25).to_radians();
        let (c, s) = (t.cos(), t.sin());
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for q in r {
            let (u, v) = (q[0] * c + q[1] * s, -q[0] * s + q[1] * c);
            x0 = x0.min(u);
            x1 = x1.max(u);
            y0 = y0.min(v);
            y1 = y1.max(v);
        }
        let (a, b) = (x1 - x0, y1 - y0);
        if a * b < best_a {
            best_a = a * b;
            best = [a.max(b), a.min(b)];
        }
    }
    best
}

/// Extrude chaque pièce (contour extérieur + trous) de son épaisseur, après mise à l'échelle.
pub fn build_pieces(outline: &Outline, default_thick: f64, scale: f64) -> Result<Pieces, String> {
    let outers: Vec<usize> = (0..outline.rings.len()).filter(|&i| !outline.is_hole[i]).collect();
    if outers.is_empty() {
        return Err("Aucun objet détecté".into());
    }
    let (mut minx, mut miny, mut maxx, mut maxy) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &i in &outers {
        for q in &outline.rings[i] {
            minx = minx.min(q[0]);
            maxx = maxx.max(q[0]);
            miny = miny.min(q[1]);
            maxy = maxy.max(q[1]);
        }
    }
    // Échelle, puis origine au coin bas-gauche de l'ensemble ; anneaux CCW.
    let rings: Vec<Vec<P2>> = outline
        .rings
        .iter()
        .map(|r| ccw(r.iter().map(|q| [(q[0] - minx) * scale, (q[1] - miny) * scale]).collect()))
        .collect();
    let mut pieces = Vec::new();
    let mut tmax: f64 = 0.0;
    for &i in &outers {
        let t = outline.thick.get(i).copied().flatten().unwrap_or(default_thick).max(0.2);
        tmax = tmax.max(t);
        let holes: Vec<&[P2]> = (0..rings.len())
            .filter(|&k| outline.is_hole[k] && outline.parent[k] == Some(i))
            .map(|k| rings[k].as_slice())
            .collect();
        let mut m = MeshBuilder { tris: Vec::new() };
        m.cap(&rings[i], &holes, t, true);
        m.cap(&rings[i], &holes, 0.0, false);
        m.wall(&rings[i], 0.0, t, true);
        for h in &holes {
            m.wall(h, 0.0, t, false);
        }
        pieces.push(Piece { ring: i, tris: m.tris, thick: t, dims: min_rect(&rings[i]), holes: holes.len() });
    }
    let size = [(maxx - minx) * scale, (maxy - miny) * scale, tmax];
    let info = if pieces.len() == 1 {
        let p = &pieces[0];
        format!("Pièce {:.1} × {:.1} × {:.1} mm", p.dims[0], p.dims[1], p.thick)
    } else {
        format!("{} pièces, encombrement {:.1} × {:.1} × {:.1} mm", pieces.len(), size[0], size[1], size[2])
    };
    let outline = Outline {
        rings,
        is_hole: outline.is_hole.clone(),
        parent: outline.parent.clone(),
        thick: outline.thick.clone(),
        sheet_h_mm: outline.sheet_h_mm,
    };
    Ok(Pieces { pieces, outline, size, info })
}

// ---------------------------------------------------------------------------
// Exports
// ---------------------------------------------------------------------------

pub fn write_stl(path: &std::path::Path, tris: &[Tri]) -> std::io::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut header = [0u8; 80];
    let h = b"Silhouette3D - piece extrudee";
    header[..h.len()].copy_from_slice(h);
    f.write_all(&header)?;
    f.write_all(&(tris.len() as u32).to_le_bytes())?;
    for t in tris {
        let u = [t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]];
        let v = [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]];
        let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 0.0 {
            n = [n[0] / l, n[1] / l, n[2] / l];
        }
        for x in n.iter().chain(t.iter().flatten()) {
            f.write_all(&x.to_le_bytes())?;
        }
        f.write_all(&[0, 0])?;
    }
    f.flush()
}

/// Contours 1:1 (pièces pleines, trous en évidement).
pub fn write_svg(path: &std::path::Path, p: &Pieces) -> std::io::Result<()> {
    let m = 2.0;
    let (w, h) = (p.size[0] + 2.0 * m, p.size[1] + 2.0 * m);
    let ring_path = |r: &[P2]| {
        let mut s = String::new();
        for (i, q) in r.iter().enumerate() {
            s += &format!("{}{:.3},{:.3} ", if i == 0 { "M" } else { "L" }, q[0] + m, h - m - q[1]);
        }
        s + "Z "
    };
    let mut d = String::new();
    for r in &p.outline.rings {
        d += &ring_path(r);
    }
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}mm" height="{h:.2}mm" viewBox="0 0 {w:.3} {h:.3}">
<path d="{d}" fill="#ccc" fill-rule="evenodd" stroke="black" stroke-width="0.1"/>
</svg>
"##
    );
    std::fs::write(path, svg)
}

pub fn write_dxf(path: &std::path::Path, p: &Pieces) -> std::io::Result<()> {
    let mut s = String::from("0\nSECTION\n2\nENTITIES\n");
    for (i, r) in p.outline.rings.iter().enumerate() {
        let layer = if p.outline.is_hole[i] { "TROUS" } else { "CONTOURS" };
        s += &format!("0\nPOLYLINE\n8\n{layer}\n66\n1\n70\n1\n");
        for q in r {
            s += &format!("0\nVERTEX\n8\n{layer}\n10\n{:.4}\n20\n{:.4}\n", q[0], q[1]);
        }
        s += &format!("0\nSEQEND\n8\n{layer}\n");
    }
    s += "0\nENDSEC\n0\nEOF\n";
    std::fs::write(path, s)
}
