//! Interface graphique (egui).

use crate::mesh;
use crate::pipeline::{PAPERS, Project, Settings};
use crate::render3d;
use crate::vision::{BrushStroke, P2};
use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, TextStyle, TextureHandle,
    TextureOptions, Vec2,
};
use std::time::{Duration, Instant};

const CUSTOM: &str = "Personnalisé";

// ---------------------------------------------------------------------------------------------
// Palette « atelier » : graphite + orange filament.
// ---------------------------------------------------------------------------------------------
const BG: Color32 = Color32::from_rgb(22, 24, 28);
const PANEL: Color32 = Color32::from_rgb(30, 33, 38);
const CARD: Color32 = Color32::from_rgb(38, 42, 49);
const CARD_STROKE: Color32 = Color32::from_rgb(54, 59, 68);
const WIDGET: Color32 = Color32::from_rgb(50, 55, 64);
const WIDGET_HOVER: Color32 = Color32::from_rgb(62, 68, 79);
const TEXT: Color32 = Color32::from_rgb(228, 231, 236);
const MUTED: Color32 = Color32::from_rgb(146, 153, 165);
const ACCENT: Color32 = Color32::from_rgb(240, 152, 56);
const ACCENT_DARK: Color32 = Color32::from_rgb(176, 104, 30);
const ON_ACCENT: Color32 = Color32::from_rgb(28, 22, 16);
const OK: Color32 = Color32::from_rgb(110, 205, 150);
const ERR: Color32 = Color32::from_rgb(240, 100, 95);
const WARN_BG: Color32 = Color32::from_rgb(64, 48, 26);

// ---------------------------------------------------------------------------------------------
// Textes des infobulles.
// ---------------------------------------------------------------------------------------------
const TIP_PAPER: &str = "Format réel de la feuille posée sous les objets. Elle sert d'étalon : \
une erreur de format fausse toutes les cotes de la pièce.";
const TIP_CUSTOM: &str = "Dimension réelle, en mm, de la zone délimitée par les 4 poignées \
(onglet Photo). Utile si la feuille est coupée sur la photo ou si vous utilisez un autre support.";
const TIP_EDGES: &str = "Recommandé. Repère les objets à leurs contours francs : les ombres, \
dont le bord est flou, sont ignorées.\n\nDécochez pour un simple seuil de luminosité : plus simple, \
mais les ombres sont incluses dans les empreintes.";
const TIP_EDGE_THR: &str = "Contraste minimal pour qu'un bord soit retenu.\n\n• Plus bas : détecte \
les objets peu contrastés (transparents, gris clair).\n• Plus haut : ignore les reflets et le grain \
du papier.";
const TIP_SEED: &str = "Les pixels plus sombres que cette fraction du blanc du papier comptent \
d'office comme objet, même sans bord net. Aide pour les objets noirs mats.\n\nTrop haut, les ombres \
franches reviennent.";
const TIP_DARK: &str = "Un pixel plus sombre que cette fraction du blanc du papier compte comme \
objet.\n\nPlus haut : détecte les objets clairs, mais aussi les ombres.";
const TIP_SAT: &str = "Saturation à partir de laquelle un pixel coloré compte comme objet, même \
s'il est clair (plastique jaune, manche rouge…).\n\nPlus bas = plus sensible, mais un papier teinté \
par l'éclairage peut être pris pour un objet.";
const TIP_MIN_AREA: &str = "Les taches plus petites que cette surface sont ignorées : poussières, \
miettes, reflets.";
const TIP_MARGIN: &str = "Bande ignorée le long du bord de la feuille, pour que la table ou \
l'ombre du bord ne soient pas prises pour un objet.";
const TIP_CLOSE: &str = "Referme les petites coupures d'un contour (reflet sur une lame, joint \
entre deux matières).\n\nTrop grand, des objets voisins se soudent.";
const TIP_FILL: &str = "Ignore les trous de l'objet : la pièce est une silhouette pleine.\n\nDécoché \
(par défaut), un trou qui laisse voir le papier est reproduit dans la pièce.";
const TIP_OFFSET: &str = "Agrandit (+) ou rétrécit (−) la pièce tout autour ; les trous varient en sens \
inverse.\n\n• Le contour détecté déborde un peu (ombre, bord flou) : valeur négative.\n• La pièce doit \
s'emboîter dans un logement : valeur négative pour du jeu.\n• Elle doit recouvrir l'original : positive.";
const TIP_SIMPLIFY: &str = "Écart toléré en simplifiant le contour. Plus haut : fichier plus \
léger, contour plus anguleux.";
const TIP_SMOOTH: &str = "Nombre de passes d'arrondi des angles du contour.\n0 = contour brut \
(angles vifs conservés), 3 = très arrondi.";
const TIP_CALIB: &str = "Recale l'échelle sur une cote mesurée au pied à coulisse.\n\n1. Onglet Contours, \
outil « Mesurer » : cliquez les deux extrémités d'une cote (les clics s'accrochent aux contours).\n\
2. Saisissez ici la valeur réelle, puis « Recaler ».\n\nToutes les cotes de la pièce sont corrigées \
dans la même proportion.";
const TIP_THICK: &str = "Épaisseur par défaut des pièces. La photo ne voit pas l'épaisseur : \
mesurez-la sur l'objet.";
const TIP_OBJ_THICK: &str = "Épaisseur propre à cet objet (numéro affiché sur l'image dans l'onglet \
Contours). Les dimensions indiquées sont celles du plus petit rectangle qui contient la pièce.";
const TIP_STL: &str = "Modèle 3D à ouvrir dans votre trancheur (Cura, PrusaSlicer, Bambu Studio…).";
const TIP_SVG: &str = "Contours vectoriels à l'échelle 1:1 : découpe laser, Inkscape, ou \
impression papier pour comparer avec l'objet.";
const TIP_DXF: &str = "Contours pour logiciel de CAO ou découpe CNC (calque CONTOURS et calque TROUS).";
const TIP_SEPARATE: &str = "Coché : un fichier STL par pièce (nom_1.stl, nom_2.stl…).\nDécoché : toutes \
les pièces dans un seul fichier, à leur place sur la feuille.";
const TIP_MEASURE_MODE: &str = "Clic : place une extrémité de la cote (s'accroche au contour proche).\n\
Deux clics donnent la longueur, qui sert à l'étalonnage.\nClic droit : efface la mesure.";
const TIP_EXCLUDE_MODE: &str = "Clic sur un objet : l'exclut (règle, tache prise pour un objet…). \
Cliquez à nouveau pour le réintégrer.";
const TIP_ADD_MODE: &str = "Peignez pour ajouter de la matière à un objet : bout manquant, \
contour mal fermé, trou à boucher.";
const TIP_ERASE_MODE: &str = "Peignez pour retirer une zone prise à tort pour un objet : ombre, \
reflet, tache, trou non détecté, deux objets collés à séparer.";

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Photo,
    Contours,
    Vue3D,
}

#[derive(PartialEq, Clone, Copy)]
enum ClickMode {
    Measure,
    Exclude,
    Add,
    Erase,
}

pub struct App {
    s: Settings,
    applied: Settings,
    project: Option<Project>,
    file_name: String,
    tab: Tab,
    click: ClickMode,
    photo_tex: Option<TextureHandle>,
    rect_tex: Option<TextureHandle>,
    view_tex: Option<TextureHandle>,
    view_key: String,
    drag_corner: Option<usize>,
    yaw: f32,
    pitch: f32,
    dirty: bool,
    last_change: Instant,
    status: String,
    pending_open: Option<std::path::PathBuf>,
    /// Objet survolé dans la liste des profondeurs (mis en évidence sur l'image).
    hover_obj: Option<u32>,
    /// Diamètre du pinceau de retouche (mm).
    brush_mm: f64,
    /// Un trait de pinceau est en cours.
    painting: bool,
    /// Zoom / déplacement de la vue Photo et de la vue Contours.
    photo_zoom: ZoomView,
    contour_zoom: ZoomView,
    /// Cote mesurée sur l'image (0 à 2 points, mm feuille, y vers le bas, avant étalonnage).
    measure: Vec<P2>,
    /// Valeur réelle saisie pour la cote mesurée (mm).
    real_mm: f64,
    /// Export d'un fichier STL par pièce.
    separate: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, initial: Option<std::path::PathBuf>) -> Self {
        apply_theme(&cc.egui_ctx);
        let s = Settings::default();
        Self {
            applied: s.clone(),
            s,
            project: None,
            file_name: String::new(),
            tab: Tab::Photo,
            click: ClickMode::Measure,
            photo_tex: None,
            rect_tex: None,
            view_tex: None,
            view_key: String::new(),
            drag_corner: None,
            yaw: -0.6,
            pitch: 0.9,
            dirty: false,
            last_change: Instant::now(),
            status: "Ouvrez une photo de l'objet posé à plat sur une feuille blanche.".into(),
            pending_open: initial,
            hover_obj: None,
            brush_mm: 4.0,
            painting: false,
            photo_zoom: ZoomView::default(),
            contour_zoom: ZoomView::default(),
            measure: Vec::new(),
            real_mm: 0.0,
            separate: false,
        }
    }

    fn open_photo(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["jpg", "jpeg", "png", "bmp", "webp", "tif", "tiff"])
            .pick_file()
        else {
            return;
        };
        self.load(ctx, &path);
    }

    fn load(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        match crate::load_photo(path) {
            Ok(img) => {
                let p = Project::new(img);
                // L'étalonnage vaut pour une photo : on repart de l'échelle de la feuille.
                self.s.scale = 1.0;
                let ci = ColorImage::from_rgb([p.photo.width() as usize, p.photo.height() as usize], p.photo.as_raw());
                self.photo_tex = Some(ctx.load_texture("photo", ci, TextureOptions::LINEAR));
                self.project = Some(p);
                self.file_name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                self.process(ctx);
                self.tab = Tab::Contours;
                self.photo_zoom = ZoomView::default();
                self.contour_zoom = ZoomView::default();
                self.measure.clear();
            }
            Err(e) => self.status = format!("Erreur d'ouverture : {e}"),
        }
    }

    fn process(&mut self, ctx: &egui::Context) {
        let Some(p) = self.project.as_mut() else { return };
        let t = Instant::now();
        if p.update(&self.s) {
            self.rect_tex = Some(ctx.load_texture("rect", overlay_image(p), TextureOptions::LINEAR));
            self.view_key.clear();
        }
        self.applied = self.s.clone();
        self.dirty = false;
        let n = p.seg.as_ref().map(|s| s.objects.len()).unwrap_or(0);
        let excl = p.excluded_labels.len();
        self.status = match p.pieces.as_ref() {
            Some(Ok(pl)) => format!(
                "{} objet(s) détecté(s){}  ·  {}  ·  {} triangles  ·  {} ms",
                n,
                if excl > 0 { format!(", {excl} ignoré(s)") } else { String::new() },
                pl.info,
                pl.pieces.iter().map(|p| p.tris.len()).sum::<usize>(),
                t.elapsed().as_millis()
            ),
            Some(Err(e)) => format!("{n} objet(s)  ·  {e}"),
            None => String::new(),
        };
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.add_space(4.0);
        ui.label(RichText::new("Silhouette3D").size(24.0).strong().color(TEXT));
        ui.label(RichText::new("Recréer un objet plat à partir d'une photo").color(MUTED));
        ui.add_space(10.0);
        let w = ui.available_width();
        if ui
            .add(primary_button("📂  Ouvrir une photo…", Vec2::new(w, 36.0)))
            .on_hover_text(
                "Photo prise du dessus, objet posé à plat sur une feuille blanche. \
                 Vous pouvez aussi glisser-déposer l'image dans la fenêtre.",
            )
            .clicked()
        {
            self.open_photo(&ctx);
        }
        if !self.file_name.is_empty() {
            ui.label(RichText::new(&self.file_name).small().color(MUTED));
        }
        ui.add_space(12.0);

        let cropped = self.project.as_ref().is_some_and(|p| p.sheet_cropped());
        let has_project = self.project.is_some();
        card(ui, "1", "Feuille de référence", |ui| {
            grid(ui, "g_paper", |ui| {
                row(ui, "Format", TIP_PAPER, |ui| {
                    egui::ComboBox::from_id_salt("paper")
                        .width(ui.spacing().slider_width + 60.0)
                        .selected_text(self.s.paper.name)
                        .show_ui(ui, |ui| {
                            for p in PAPERS {
                                ui.selectable_value(&mut self.s.paper, p, p.name);
                            }
                            if ui.selectable_label(self.s.paper.name == CUSTOM, CUSTOM).clicked() {
                                self.s.paper.name = CUSTOM;
                            }
                        })
                        .response
                });
                if self.s.paper.name == CUSTOM {
                    row(ui, "Grand côté", TIP_CUSTOM, |ui| {
                        ui.add(egui::DragValue::new(&mut self.s.paper.long).range(20.0..=2000.0).speed(0.5).suffix(" mm"))
                    });
                    row(ui, "Petit côté", TIP_CUSTOM, |ui| {
                        ui.add(egui::DragValue::new(&mut self.s.paper.short).range(20.0..=2000.0).speed(0.5).suffix(" mm"))
                    });
                }
            });
            if cropped {
                callout(
                    ui,
                    "⚠  La feuille semble coupée par le cadrage : l'échelle risque d'être fausse. Reprenez la photo \
                     avec un peu de table visible tout autour, ou choisissez « Personnalisé » avec les dimensions \
                     de la zone visible.",
                );
            }
            if has_project
                && ui
                    .button("⟲  Re-détecter les coins")
                    .on_hover_text("Relance la recherche automatique de la feuille, par exemple après avoir déplacé une poignée par erreur.")
                    .clicked()
            {
                let p = self.project.as_mut().unwrap();
                if let Some(c) = crate::vision::detect_paper(&p.photo) {
                    p.corners = c;
                    self.dirty = true;
                }
            }
        });

        card(ui, "2", "Détection des objets", |ui| {
            ui.checkbox(&mut self.s.seg.edges, "Par bords nets (ignore les ombres)")
                .on_hover_ui(|ui| tip_ui(ui, "Détection par bords nets", TIP_EDGES));
            ui.add_space(4.0);
            grid(ui, "g_seg", |ui| {
                if self.s.seg.edges {
                    row(ui, "Force des bords", TIP_EDGE_THR, |ui| {
                        ui.add(egui::Slider::new(&mut self.s.seg.edge_thr, 15.0..=200.0).max_decimals(0))
                    });
                    row(ui, "Zones très sombres", TIP_SEED, |ui| ui.add(egui::Slider::new(&mut self.s.seg.seed_dark, 0.1..=0.9)));
                } else {
                    row(ui, "Seuil sombre", TIP_DARK, |ui| ui.add(egui::Slider::new(&mut self.s.seg.dark, 0.40..=0.97)));
                }
                row(ui, "Seuil couleur", TIP_SAT, |ui| ui.add(egui::Slider::new(&mut self.s.seg.sat, 0.05..=1.0)));
                row(ui, "Surface minimale", TIP_MIN_AREA, |ui| {
                    ui.add(
                        egui::Slider::new(&mut self.s.seg.min_area_mm2, 5.0..=2000.0)
                            .logarithmic(true)
                            .max_decimals(0)
                            .suffix(" mm²"),
                    )
                });
                row(ui, "Marge au bord", TIP_MARGIN, |ui| {
                    ui.add(egui::Slider::new(&mut self.s.seg.margin_mm, 0.0..=20.0).suffix(" mm"))
                });
                row(ui, "Recollage", TIP_CLOSE, |ui| ui.add(egui::Slider::new(&mut self.s.seg.close_mm, 0.0..=5.0).suffix(" mm")));
            });
            ui.checkbox(&mut self.s.seg.fill_holes, "Silhouette pleine (ignorer les trous)")
                .on_hover_ui(|ui| tip_ui(ui, "Silhouette pleine", TIP_FILL));
        });

        card(ui, "3", "Contour", |ui| {
            grid(ui, "g_contour", |ui| {
                row(ui, "Correction de taille", TIP_OFFSET, |ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.s.offset_mm)
                            .range(-5.0..=5.0)
                            .speed(0.01)
                            .fixed_decimals(2)
                            .suffix(" mm"),
                    )
                });
                row(ui, "Simplification", TIP_SIMPLIFY, |ui| {
                    ui.add(egui::Slider::new(&mut self.s.simplify_mm, 0.02..=1.0).logarithmic(true).suffix(" mm"))
                });
                row(ui, "Lissage", TIP_SMOOTH, |ui| ui.add(egui::Slider::new(&mut self.s.smooth, 0..=3)));
            });
        });

        card(ui, "4", "Étalonnage", |ui| self.calibration(ui));

        card(ui, "5", "Pièces", |ui| {
            grid(ui, "g_thick", |ui| {
                row(ui, "Épaisseur", TIP_THICK, |ui| {
                    ui.add(egui::DragValue::new(&mut self.s.thickness).range(0.2..=200.0).speed(0.05).max_decimals(2).suffix(" mm"))
                });
            });
            self.thick_list(ui);
            if let Some(Some(r)) = self.project.as_ref().map(|p| p.pieces.as_ref()) {
                ui.add_space(4.0);
                match r {
                    Ok(pl) => ui.label(RichText::new(format!("Résultat : {}", pl.info)).color(OK)),
                    Err(e) => ui.label(RichText::new(format!("⚠  {e}")).color(ERR)),
                };
            }
        });

        card(ui, "6", "Exporter", |ui| {
            let ok = matches!(self.project.as_ref().and_then(|p| p.pieces.as_ref()), Some(Ok(_)));
            let enabled = ok && !self.dirty;
            let bw = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
            ui.horizontal(|ui| {
                for (label, ext, tip) in [("STL", "stl", TIP_STL), ("SVG", "svg", TIP_SVG), ("DXF", "dxf", TIP_DXF)] {
                    let b = ui
                        .add_enabled(enabled, egui::Button::new(RichText::new(label).strong()).min_size(Vec2::new(bw, 32.0)))
                        .on_hover_text(tip)
                        .on_disabled_hover_text("Ouvrez une photo et attendez la fin du calcul.");
                    if b.clicked() {
                        self.export(ext);
                    }
                }
            });
            ui.checkbox(&mut self.separate, "Un fichier STL par pièce")
                .on_hover_ui(|ui| tip_ui(ui, "Un fichier par pièce", TIP_SEPARATE));
        });

        egui::CollapsingHeader::new(RichText::new("💡  Conseils de prise de vue").color(MUTED)).show(ui, tips_ui);
        ui.add_space(8.0);
    }

    /// Étalonnage : cote mesurée sur l'image → valeur réelle → facteur d'échelle.
    fn calibration(&mut self, ui: &mut egui::Ui) {
        let raw = (self.measure.len() == 2)
            .then(|| (self.measure[0][0] - self.measure[1][0]).hypot(self.measure[0][1] - self.measure[1][1]));
        match raw {
            None => {
                ui.label(
                    RichText::new("Onglet Contours, outil « Mesurer » : cliquez les deux bouts d'une cote connue.")
                        .small()
                        .color(MUTED),
                )
                .on_hover_ui(|ui| tip_ui(ui, "Étalonnage", TIP_CALIB));
            }
            Some(raw) => {
                let shown = raw * self.s.scale;
                if self.real_mm <= 0.0 {
                    self.real_mm = (shown * 10.0).round() / 10.0;
                }
                grid(ui, "g_calib", |ui| {
                    row(ui, "Cote mesurée", TIP_CALIB, |ui| ui.label(RichText::new(format!("{shown:.2} mm")).strong()));
                    row(ui, "Cote réelle", TIP_CALIB, |ui| {
                        ui.add(egui::DragValue::new(&mut self.real_mm).range(0.5..=2000.0).speed(0.05).fixed_decimals(2).suffix(" mm"))
                    });
                });
                if ui
                    .add_enabled(raw > 0.5, egui::Button::new("Recaler l'échelle"))
                    .on_hover_ui(|ui| tip_ui(ui, "Étalonnage", TIP_CALIB))
                    .clicked()
                {
                    self.s.scale = self.real_mm / raw;
                }
            }
        }
        if (self.s.scale - 1.0).abs() > 1e-9 {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Échelle corrigée : {:+.2} %", (self.s.scale - 1.0) * 100.0)).color(ACCENT),
                );
                if ui.small_button("⟲").on_hover_text("Revenir à l'échelle donnée par la feuille.").clicked() {
                    self.s.scale = 1.0;
                }
            });
        }
    }

    /// Liste des objets avec leurs dimensions et leur épaisseur, modifiable une par une.
    fn thick_list(&mut self, ui: &mut egui::Ui) {
        let ppm = self.applied.ppm;
        let default = self.s.thickness;
        let Some(p) = self.project.as_mut() else { return };
        let Some(seg) = p.seg.as_ref() else { return };
        let objs: Vec<(usize, crate::vision::ObjInfo)> = seg
            .objects
            .iter()
            .cloned()
            .enumerate()
            .filter(|(_, o)| !p.excluded_labels.contains(&o.label))
            .collect();
        if objs.is_empty() {
            return;
        }
        let dims: Vec<Option<[f64; 2]>> = objs
            .iter()
            .map(|(_, o)| {
                let r = p.piece_of(o.label)?;
                let pcs = p.pieces.as_ref()?.as_ref().ok()?;
                pcs.pieces.iter().find(|pc| pc.ring == r).map(|pc| pc.dims)
            })
            .collect();
        ui.add_space(6.0);
        ui.label(RichText::new("Par objet").strong().color(TEXT))
            .on_hover_ui(|ui| tip_ui(ui, "Épaisseur par objet", TIP_OBJ_THICK));
        let mut changed = false;
        grid(ui, "g_thicks", |ui| {
            for ((k, o), dim) in objs.iter().zip(&dims) {
                let custom = p.custom_thick(o.label, ppm);
                let hot = self.hover_obj == Some(o.label);
                let l = ui
                    .horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        badge(ui, &format!("{}", k + 1), hot || custom.is_some());
                        let txt = match dim {
                            Some(d) => format!("{:.1} × {:.1}", d[0], d[1]),
                            None => "—".into(),
                        };
                        ui.label(RichText::new(txt).small().color(MUTED));
                    })
                    .response
                    .interact(Sense::hover());
                let mut t = custom.unwrap_or(default);
                let r = ui
                    .horizontal(|ui| {
                        let mut txt = egui::DragValue::new(&mut t).range(0.2..=200.0).speed(0.05).max_decimals(2).suffix(" mm");
                        if custom.is_none() {
                            txt = txt.prefix("défaut ");
                        }
                        let dv = ui.add(txt);
                        if dv.changed() {
                            p.set_thick(o.label, o.sample_mm, Some(t), ppm);
                            changed = true;
                        }
                        if custom.is_some()
                            && ui.small_button("⟲").on_hover_text("Revenir à l'épaisseur par défaut.").clicked()
                        {
                            p.set_thick(o.label, o.sample_mm, None, ppm);
                            changed = true;
                        }
                        dv
                    })
                    .inner;
                if l.hovered() || r.hovered() {
                    self.hover_obj = Some(o.label);
                }
                l.on_hover_ui(|ui| tip_ui(ui, &format!("Objet {}", k + 1), TIP_OBJ_THICK));
                r.on_hover_ui(|ui| tip_ui(ui, &format!("Objet {}", k + 1), TIP_OBJ_THICK));
                ui.end_row();
            }
        });
        if changed {
            self.dirty = true;
            self.last_change = Instant::now();
        }
    }

    fn export(&mut self, ext: &str) {
        let Some(Some(Ok(pieces))) = self.project.as_ref().map(|p| p.pieces.as_ref()) else { return };
        let stem = std::path::Path::new(&self.file_name)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "piece".into());
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(format!("{stem}_piece.{ext}"))
            .add_filter(ext.to_uppercase(), &[ext])
            .save_file()
        else {
            return;
        };
        let r = match ext {
            "stl" if self.separate && pieces.pieces.len() > 1 => {
                let base = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                pieces.pieces.iter().enumerate().try_for_each(|(k, pc)| {
                    mesh::write_stl(&path.with_file_name(format!("{base}_{}.stl", k + 1)), &pc.tris)
                })
            }
            "stl" => mesh::write_stl(&path, &pieces.all_tris()),
            "svg" => mesh::write_svg(&path, pieces),
            _ => mesh::write_dxf(&path, pieces),
        };
        self.status = match r {
            Ok(()) if ext == "stl" && self.separate && pieces.pieces.len() > 1 => {
                format!("Exporté : {} fichiers STL dans {}", pieces.pieces.len(), path.parent().map(|d| d.display().to_string()).unwrap_or_default())
            }
            Ok(()) => format!("Exporté : {}", path.display()),
            Err(e) => format!("Erreur d'export : {e}"),
        };
    }

    fn photo_view(&mut self, ui: &mut egui::Ui) {
        let (Some(p), Some(tex)) = (self.project.as_mut(), self.photo_tex.as_ref()) else { return };
        ui.horizontal(|ui| {
            hint(ui, "Faites glisser les 4 poignées sur les coins de la feuille. Le calcul se relance au relâchement.");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.photo_zoom.bar(ui));
        });
        let (iw, ih) = (p.photo.width() as f32, p.photo.height() as f32);
        let (view, rect, resp, panning) = self.photo_zoom.show(ui, iw, ih);
        let sc = rect.width() / iw;
        let to_screen = |q: P2| Pos2::new(rect.min.x + q[0] as f32 * sc, rect.min.y + q[1] as f32 * sc);
        let painter = ui.painter_at(view);
        painter.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        if resp.drag_started_by(egui::PointerButton::Primary) && !panning {
            if let Some(pos) = resp.interact_pointer_pos() {
                self.drag_corner = (0..4)
                    .map(|i| (i, to_screen(p.corners[i]).distance(pos)))
                    .filter(|(_, d)| *d < 30.0)
                    .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
                    .map(|(i, _)| i);
            }
        }
        if let (Some(i), Some(pos)) = (self.drag_corner, resp.interact_pointer_pos()) {
            if resp.dragged() {
                p.corners[i] = [((pos.x - rect.min.x) / sc) as f64, ((pos.y - rect.min.y) / sc) as f64];
            }
        }
        if resp.drag_stopped() && self.drag_corner.is_some() {
            self.drag_corner = None;
            self.dirty = true;
            self.last_change = Instant::now();
        }
        let hover = resp.hover_pos();
        let pts: Vec<Pos2> = p.corners.iter().map(|c| to_screen(*c)).collect();
        painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(3.0, Color32::from_black_alpha(120))));
        painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(1.8, ACCENT)));
        for (i, q) in pts.iter().enumerate() {
            let hot = self.drag_corner == Some(i) || hover.is_some_and(|h| h.distance(*q) < 30.0);
            let r = if hot { 10.0 } else { 7.5 };
            painter.circle_filled(*q, r + 2.0, Color32::from_black_alpha(140));
            painter.circle_filled(*q, r, ACCENT);
            painter.circle_filled(*q, 2.5, ON_ACCENT);
            if i == 0 {
                let t = *q + Vec2::new(14.0, -14.0);
                let galley = painter.layout_no_wrap("grand côté →".into(), FontId::proportional(13.0), ON_ACCENT);
                let bg = Rect::from_min_size(t - Vec2::new(0.0, galley.size().y), galley.size()).expand2(Vec2::new(6.0, 3.0));
                painter.rect_filled(bg, 4.0, ACCENT);
                painter.galley(bg.min + Vec2::new(6.0, 3.0), galley, ON_ACCENT);
            }
        }
        if hover.is_some_and(|h| pts.iter().any(|q| h.distance(*q) < 30.0)) || self.drag_corner.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        ZoomView::pan_cursor(ui, &resp, panning);
    }

    fn contour_view(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Clic sur l'image :").color(MUTED));
            segmented(
                ui,
                &mut self.click,
                &[
                    (ClickMode::Measure, "📏  Mesurer", TIP_MEASURE_MODE),
                    (ClickMode::Exclude, "⊘  Ignorer", TIP_EXCLUDE_MODE),
                    (ClickMode::Add, "✚  Ajouter", TIP_ADD_MODE),
                    (ClickMode::Erase, "━  Gommer", TIP_ERASE_MODE),
                ],
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| self.contour_zoom.bar(ui));
        });
        ui.horizontal_wrapped(|ui| {
            legend(ui, Color32::from_rgb(70, 130, 240), "objet");
            legend(ui, Color32::from_rgb(230, 70, 70), "ignoré");
            legend(ui, ACCENT_DARK, "contour");
            legend(ui, Color32::from_rgb(255, 200, 80), "trou");
            ui.add_space(10.0);
        ui.label(
            RichText::new(match self.click {
                ClickMode::Measure => "Cliquez les deux extrémités d'une cote (accroche aux contours) ; clic droit pour effacer. Puis saisissez la valeur réelle dans « Étalonnage ».",
                ClickMode::Exclude => "Cliquez sur un objet pour l'ignorer ou le réintégrer.",
                ClickMode::Add => "Peignez sur l'image pour compléter un objet (zone bleue). Ctrl+Z annule le dernier trait.",
                ClickMode::Erase => "Peignez sur l'image pour retirer une zone détectée à tort. Ctrl+Z annule le dernier trait.",
            })
            .small()
            .color(MUTED),
        );
        });
        let brush = matches!(self.click, ClickMode::Add | ClickMode::Erase);
        let mut strokes_changed = false;
        if let Some(p) = self.project.as_mut() {
            let n = p.strokes.len();
            if brush {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Pinceau").color(MUTED));
                    ui.add(egui::Slider::new(&mut self.brush_mm, 1.0..=30.0).suffix(" mm").logarithmic(true))
                        .on_hover_text("Diamètre du pinceau, en mm sur la feuille.");
                    ui.add_space(8.0);
                    if ui.add_enabled(n > 0, egui::Button::new("↶  Annuler")).on_hover_text("Retire le dernier trait (Ctrl+Z).").clicked() {
                        p.strokes.pop();
                        strokes_changed = true;
                    }
                    if ui.add_enabled(n > 0, egui::Button::new("Tout effacer")).on_hover_text("Retire toutes les retouches à la main.").clicked() {
                        p.strokes.clear();
                        strokes_changed = true;
                    }
                    if n > 0 {
                        ui.label(RichText::new(format!("{n} retouche(s)")).small().color(MUTED));
                    }
                });
            } else if n > 0 {
                hint(ui, &format!("{n} retouche(s) à la main : outils « Ajouter » / « Gommer » pour les modifier."));
            }
            if n > 0 && !self.painting && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                p.strokes.pop();
                strokes_changed = true;
            }
        }
        if strokes_changed {
            self.dirty = true;
            self.last_change = Instant::now() - Duration::from_secs(1);
        }
        ui.add_space(4.0);
        let (Some(p), Some(tex)) = (self.project.as_mut(), self.rect_tex.as_ref()) else { return };
        let ppm = self.applied.ppm;
        let [tw, th] = tex.size();
        let (view, rect, resp, panning) = self.contour_zoom.show(ui, tw as f32, th as f32);
        let sc = rect.width() / tw as f32 * ppm as f32; // pixels écran par mm
        let painter = ui.painter_at(view);
        painter.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let to_screen = |q: P2| Pos2::new(rect.min.x + q[0] as f32 * sc, rect.min.y + q[1] as f32 * sc);
        if let Some(o) = &p.outline {
            for (i, r) in o.rings.iter().enumerate() {
                let pts: Vec<Pos2> = r.iter().map(|q| to_screen([q[0], o.sheet_h_mm - q[1]])).collect();
                let col = if o.is_hole[i] { Color32::from_rgb(255, 200, 80) } else { ACCENT_DARK };
                painter.add(egui::Shape::closed_line(pts, Stroke::new(2.0, col)));
            }
        }
        if let (Some(seg), Some(o)) = (p.seg.as_ref(), p.outline.as_ref()) {
            let _ = o;
            for (k, ob) in seg.objects.iter().enumerate() {
                if p.excluded_labels.contains(&ob.label) {
                    continue;
                }
                let c = to_screen(ob.sample_mm);
                let custom = p.custom_thick(ob.label, ppm);
                let hot = self.hover_obj == Some(ob.label);
                let txt = match custom {
                    Some(d) => format!("{}  ·  ép. {:.1}", k + 1, d),
                    None => format!("{}", k + 1),
                };
                let fill = if hot || custom.is_some() { ACCENT } else { Color32::from_rgb(40, 44, 52) };
                let fg = if hot || custom.is_some() { ON_ACCENT } else { TEXT };
                let galley = painter.layout_no_wrap(txt, FontId::proportional(if hot { 16.0 } else { 13.0 }), fg);
                let sz = galley.size() + Vec2::new(14.0, 6.0);
                let r = Rect::from_center_size(c, Vec2::new(sz.x.max(sz.y), sz.y));
                painter.rect_filled(r.expand(1.5), sz.y * 0.5 + 1.5, Color32::from_black_alpha(120));
                painter.rect_filled(r, sz.y * 0.5, fill);
                painter.galley(r.center() - galley.size() * 0.5, galley, fg);
            }
        }
        for e in &p.excluded_pts {
            let c = to_screen(*e);
            let d = 7.0;
            painter.circle_filled(c, 12.0, Color32::from_rgb(230, 70, 70));
            painter.line_segment([c + Vec2::new(-d, -d) * 0.7, c + Vec2::new(d, d) * 0.7], Stroke::new(2.5, Color32::WHITE));
            painter.line_segment([c + Vec2::new(-d, d) * 0.7, c + Vec2::new(d, -d) * 0.7], Stroke::new(2.5, Color32::WHITE));
        }
        // Trait en cours (ou pas encore recalculé) : affiché tel quel.
        if self.painting || self.dirty {
            if let Some(st) = p.strokes.last() {
                let col = if st.add { Color32::from_rgba_unmultiplied(70, 200, 120, 120) } else { Color32::from_rgba_unmultiplied(235, 80, 80, 120) };
                let r = st.radius_mm as f32 * sc;
                let pts: Vec<Pos2> = st.pts.iter().map(|q| to_screen(*q)).collect();
                for w in pts.windows(2) {
                    painter.line_segment([w[0], w[1]], Stroke::new(2.0 * r, col));
                }
                for c in &pts {
                    painter.circle_filled(*c, r, col);
                }
            }
        }
        if brush && !panning {
            if let Some(h) = resp.hover_pos() {
                let col = if self.click == ClickMode::Add { Color32::from_rgb(70, 200, 120) } else { Color32::from_rgb(235, 80, 80) };
                painter.circle_stroke(h, (self.brush_mm * 0.5) as f32 * sc, Stroke::new(1.5, col));
            }
        }
        let to_mm = |pos: Pos2| -> P2 { [((pos.x - rect.min.x) / sc) as f64, ((pos.y - rect.min.y) / sc) as f64] };
        // Point de mesure : accroché au contour le plus proche (à moins de 12 px écran).
        let snap = |q: P2| -> (P2, bool) {
            let Some(o) = p.outline.as_ref() else { return (q, false) };
            let mut best = (12.0 / sc as f64, q, false);
            for r in &o.rings {
                for k in 0..r.len() {
                    let a = [r[k][0], o.sheet_h_mm - r[k][1]];
                    let b = [r[(k + 1) % r.len()][0], o.sheet_h_mm - r[(k + 1) % r.len()][1]];
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let l2 = dx * dx + dy * dy;
                    let t = if l2 > 0.0 { (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                    let c = [a[0] + t * dx, a[1] + t * dy];
                    let d = (c[0] - q[0]).hypot(c[1] - q[1]);
                    if d < best.0 {
                        best = (d, c, true);
                    }
                }
            }
            (best.1, best.2)
        };
        let measuring = self.click == ClickMode::Measure;
        // Cote : segment, extrémités et longueur (étalonnage compris).
        let mut pts: Vec<P2> = self.measure.clone();
        let mut preview = None;
        if measuring && !panning && pts.len() == 1 {
            if let Some(h) = resp.hover_pos() {
                let (q, _) = snap(to_mm(h));
                pts.push(q);
                preview = Some(q);
            }
        }
        if let Some(&a) = pts.first() {
            let sa = to_screen(a);
            let col = Color32::from_rgb(90, 230, 255);
            if let Some(&b) = pts.get(1) {
                let sb = to_screen(b);
                painter.line_segment([sa, sb], Stroke::new(4.0, Color32::from_black_alpha(140)));
                painter.line_segment([sa, sb], Stroke::new(2.0, col));
                let len = (a[0] - b[0]).hypot(a[1] - b[1]) * self.applied.scale;
                let galley = painter.layout_no_wrap(format!("{len:.2} mm"), FontId::proportional(15.0), Color32::BLACK);
                let mid = sa + (sb - sa) * 0.5 + Vec2::new(0.0, -16.0);
                let r = Rect::from_center_size(mid, galley.size() + Vec2::new(12.0, 6.0));
                painter.rect_filled(r, 5.0, col);
                painter.galley(r.center() - galley.size() * 0.5, galley, Color32::BLACK);
            }
            for q in &pts {
                let c = to_screen(*q);
                painter.circle_filled(c, 5.0, Color32::from_black_alpha(160));
                painter.circle_filled(c, 3.5, col);
            }
        }
        if resp.hovered() && !panning {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            if measuring && preview.is_none() {
                if let Some(h) = resp.hover_pos() {
                    let (q, snapped) = snap(to_mm(h));
                    if snapped {
                        painter.circle_stroke(to_screen(q), 6.0, Stroke::new(1.5, Color32::from_rgb(90, 230, 255)));
                    }
                }
            }
            if measuring {
                ui.ctx().request_repaint();
            }
        }
        ZoomView::pan_cursor(ui, &resp, panning);
        let mut changed = false;
        if brush && (!panning || self.painting) {
            let add = self.click == ClickMode::Add;
            let radius_mm = self.brush_mm * 0.5;
            if resp.drag_started_by(egui::PointerButton::Primary) {
                let start = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
                if let Some(pos) = start {
                    p.strokes.push(BrushStroke { add, radius_mm, pts: vec![to_mm(pos)] });
                    self.painting = true;
                }
            }
            if self.painting {
                if let (Some(pos), Some(st)) = (resp.interact_pointer_pos(), p.strokes.last_mut()) {
                    let q = to_mm(pos);
                    let last = *st.pts.last().unwrap();
                    if (q[0] - last[0]).hypot(q[1] - last[1]) > (st.radius_mm * 0.3).max(0.2) {
                        st.pts.push(q);
                    }
                }
                if resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                    self.painting = false;
                    changed = true;
                }
            } else if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    p.strokes.push(BrushStroke { add, radius_mm, pts: vec![to_mm(pos)] });
                    changed = true;
                }
            }
            if resp.hovered() || self.painting {
                ui.ctx().request_repaint();
            }
        }
        if changed {
            self.dirty = true;
            self.last_change = Instant::now() - Duration::from_secs(1);
        }
        if measuring && !panning && resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if self.measure.len() >= 2 {
                    self.measure.clear();
                }
                self.measure.push(snap(to_mm(pos)).0);
                self.real_mm = 0.0;
            }
        }
        if measuring && !panning && resp.secondary_clicked() {
            self.measure.clear();
        }
        if !brush && !measuring && !panning && resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let q = to_mm(pos);
                match self.click {
                    ClickMode::Measure => {}
                    ClickMode::Add | ClickMode::Erase => {}
                    ClickMode::Exclude => {
                        if let Some(l) = p.label_at(q, ppm) {
                            let before = p.excluded_pts.len();
                            let labels: Vec<Option<u32>> = p.excluded_pts.iter().map(|e| p.label_at(*e, ppm)).collect();
                            let mut it = labels.into_iter();
                            p.excluded_pts.retain(|_| it.next().flatten() != Some(l));
                            if p.excluded_pts.len() == before {
                                p.excluded_pts.push(q);
                            }
                        }
                    }
                }
                self.dirty = true;
                self.last_change = Instant::now() - Duration::from_secs(1);
            }
        }
    }

    fn view3d(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.project.as_ref() else { return };
        let plate = match p.pieces.as_ref() {
            Some(Ok(pl)) => pl,
            Some(Err(e)) => {
                callout(ui, &format!("⚠  {e}"));
                return;
            }
            None => return,
        };
        ui.horizontal(|ui| {
            hint(ui, "Faites glisser pour tourner la vue.");
            if ui.small_button("⟲ Vue par défaut").on_hover_text("Revenir à l'angle de vue initial.").clicked() {
                self.yaw = -0.6;
                self.pitch = 0.9;
            }
        });
        let avail = ui.available_size();
        let (w, h) = ((avail.x as usize).clamp(64, 1400), (avail.y as usize).clamp(64, 1000));
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w as f32, h as f32), Sense::drag());
        if resp.dragged() {
            let d = resp.drag_delta();
            self.yaw += d.x * 0.01;
            self.pitch = (self.pitch + d.y * 0.01).clamp(-1.5, 1.5);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        let n: usize = plate.pieces.iter().map(|p| p.tris.len()).sum();
        let key = format!("{w}x{h}{}{}{}", self.yaw, self.pitch, n);
        if key != self.view_key || self.view_tex.is_none() {
            let px = render3d::render(&plate.all_tris(), w, h, self.yaw, self.pitch, true);
            let ci = ColorImage::from_rgba_unmultiplied([w, h], &px);
            self.view_tex = Some(ui.ctx().load_texture("view3d", ci, TextureOptions::LINEAR));
            self.view_key = key;
        }
        if let Some(t) = &self.view_tex {
            ui.painter().image(t.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        let s = plate.size;
        ui.painter().text(
            rect.left_bottom() + Vec2::new(12.0, -12.0),
            egui::Align2::LEFT_BOTTOM,
            format!("{:.1} × {:.1} × {:.1} mm", s[0], s[1], s[2]),
            FontId::proportional(15.0),
            MUTED,
        );
    }

    fn empty_state(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.5 - 220.0).max(20.0));
            egui::Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.5, CARD_STROKE))
                .corner_radius(16)
                .inner_margin(32)
                .show(ui, |ui| {
                    ui.set_width(460.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("📷").size(54.0).color(ACCENT));
                        ui.add_space(6.0);
                        ui.label(RichText::new("Glissez une photo ici").size(22.0).strong().color(TEXT));
                        ui.label(RichText::new("ou").color(MUTED));
                        ui.add_space(4.0);
                        if ui.add(primary_button("📂  Ouvrir une photo…", Vec2::new(240.0, 38.0))).clicked() {
                            self.open_photo(&ctx);
                        }
                        ui.add_space(18.0);
                    });
                    ui.label(RichText::new("Pour une bonne photo").strong().color(TEXT));
                    ui.add_space(2.0);
                    tips_ui(ui);
                });
        });
    }
}

// ---------------------------------------------------------------------------------------------
// Thème et petits composants d'interface.
// ---------------------------------------------------------------------------------------------

fn apply_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.text_styles.insert(TextStyle::Body, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(14.5));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(TextStyle::Heading, FontId::proportional(22.0));
        s.spacing.item_spacing = Vec2::new(8.0, 7.0);
        s.spacing.button_padding = Vec2::new(10.0, 5.0);
        s.spacing.interact_size.y = 24.0;
        s.spacing.slider_width = 130.0;
        s.spacing.tooltip_width = 320.0;
        s.interaction.tooltip_delay = 0.25;

        let v = &mut s.visuals;
        v.panel_fill = PANEL;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, CARD_STROKE);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = BG;
        v.faint_bg_color = CARD;
        v.hyperlink_color = ACCENT;
        v.warn_fg_color = ACCENT;
        v.error_fg_color = ERR;
        v.slider_trailing_fill = true;
        v.selection.bg_fill = ACCENT_DARK;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        let r = CornerRadius::same(6);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = CARD;
        w.noninteractive.weak_bg_fill = CARD;
        w.noninteractive.bg_stroke = Stroke::new(1.0, CARD_STROKE);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.noninteractive.corner_radius = r;
        w.inactive.bg_fill = WIDGET;
        w.inactive.weak_bg_fill = WIDGET;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        w.inactive.corner_radius = r;
        w.hovered.bg_fill = WIDGET_HOVER;
        w.hovered.weak_bg_fill = WIDGET_HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
        w.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
        w.hovered.corner_radius = r;
        w.active.bg_fill = ACCENT;
        w.active.weak_bg_fill = ACCENT_DARK;
        w.active.bg_stroke = Stroke::new(1.0, ACCENT);
        w.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
        w.active.corner_radius = r;
        w.open.bg_fill = WIDGET_HOVER;
        w.open.weak_bg_fill = WIDGET_HOVER;
        w.open.bg_stroke = Stroke::new(1.0, ACCENT);
        w.open.fg_stroke = Stroke::new(1.0, TEXT);
        w.open.corner_radius = r;
    });
}

fn primary_button(text: &str, size: Vec2) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).strong().size(15.0).color(ON_ACCENT))
        .fill(ACCENT)
        .corner_radius(8)
        .min_size(size)
}

/// Carte de section : pastille numérotée + titre + contenu.
fn card(ui: &mut egui::Ui, num: &str, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_STROKE))
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 11.0, ACCENT);
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, num, FontId::proportional(13.0), ON_ACCENT);
                ui.label(RichText::new(title).size(15.5).strong().color(TEXT));
            });
            ui.add_space(6.0);
            add(ui);
        });
    ui.add_space(10.0);
}

/// Pastille numérotée (objet).
fn badge(ui: &mut egui::Ui, text: &str, on: bool) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 10.0, if on { ACCENT } else { WIDGET_HOVER });
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, text, FontId::proportional(12.0), if on { ON_ACCENT } else { TEXT });
}

fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([10.0, 8.0]).min_col_width(140.0).show(ui, add);
}

/// Ligne de réglage : libellé (avec pastille « i ») + widget, même infobulle sur les deux.
fn row(ui: &mut egui::Ui, label: &str, tip: &str, add: impl FnOnce(&mut egui::Ui) -> egui::Response) {
    let l = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(label).color(TEXT));
            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            let c = r.center() + Vec2::new(0.0, 1.0);
            ui.painter().circle_stroke(c, 6.0, Stroke::new(1.0, MUTED));
            ui.painter().text(c, egui::Align2::CENTER_CENTER, "i", FontId::proportional(10.0), MUTED);
        })
        .response
        .interact(Sense::hover());
    l.on_hover_ui(|ui| tip_ui(ui, label, tip));
    add(ui).on_hover_ui(|ui| tip_ui(ui, label, tip));
    ui.end_row();
}

fn tip_ui(ui: &mut egui::Ui, title: &str, body: &str) {
    ui.label(RichText::new(title).strong().color(ACCENT));
    ui.label(body);
}

/// Groupe de boutons exclusifs.
fn segmented<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, opts: &[(T, &str, &str)]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (v, label, tip) in opts {
            let sel = *value == *v;
            let text = RichText::new(*label).color(if sel { ON_ACCENT } else { TEXT });
            let b = egui::Button::new(if sel { text.strong() } else { text })
                .fill(if sel { ACCENT } else { WIDGET })
                .corner_radius(6)
                .min_size(Vec2::new(0.0, 28.0));
            if ui.add(b).on_hover_ui(|ui| tip_ui(ui, label, tip)).clicked() {
                *value = *v;
            }
        }
    });
}

fn callout(ui: &mut egui::Ui, text: &str) {
    egui::Frame::new()
        .fill(WARN_BG)
        .stroke(Stroke::new(1.0, ACCENT_DARK))
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).color(Color32::from_rgb(250, 210, 160)));
        });
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(MUTED));
}

fn legend(ui: &mut egui::Ui, col: Color32, text: &str) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
    ui.painter().rect_filled(r, 3.0, col);
    ui.label(RichText::new(text).small().color(MUTED));
}

fn tips_ui(ui: &mut egui::Ui) {
    for t in [
        "Objet bien à plat, feuille entière visible, posée sur un fond plus sombre.",
        "Photo bien à la verticale, prise d'au moins 1 m (zoom ×2) pour limiter la perspective.",
        "Lumière diffuse : évitez les ombres portées, surtout dans les trous.",
        "Objets à au moins 5 mm du bord de la feuille et non collés entre eux.",
        "Mesurez une cote au pied à coulisse pour l'étalonnage : c'est le plus précis.",
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("•").color(ACCENT));
            ui.label(RichText::new(t).color(MUTED));
        });
    }
}

/// Image redressée avec les objets détectés teintés (bleu) ou ignorés (rouge).
fn overlay_image(p: &Project) -> ColorImage {
    let img = p.rectified.as_ref().unwrap();
    let seg = p.seg.as_ref().unwrap();
    let mut px = Vec::with_capacity(seg.w * seg.h * 3);
    for (i, c) in img.pixels().enumerate() {
        let l = seg.labels[i];
        let (mut r, mut g, mut b) = (c[0] as f32, c[1] as f32, c[2] as f32);
        if l != 0 {
            let tint = if p.excluded_labels.contains(&l) { [230.0, 70.0, 70.0] } else { [70.0, 130.0, 240.0] };
            r = r * 0.6 + tint[0] * 0.4;
            g = g * 0.6 + tint[1] * 0.4;
            b = b * 0.6 + tint[2] * 0.4;
        }
        px.extend_from_slice(&[r as u8, g as u8, b as u8]);
    }
    ColorImage::from_rgb([seg.w, seg.h], &px)
}

/// Zoom et déplacement d'une image dans l'espace disponible.
/// Molette (ou Ctrl+molette, pincement) : zoom centré sur la souris.
/// Bouton du milieu, ou Espace + clic gauche, glissé : déplacement. Double-clic milieu : ajuster.
#[derive(Clone, Copy)]
struct ZoomView {
    zoom: f32,
    /// Décalage du centre de l'image par rapport au centre de la vue (pixels écran).
    pan: Vec2,
    /// Zoom demandé par les boutons, appliqué au prochain affichage (centre de la vue).
    pending: f32,
}

impl Default for ZoomView {
    fn default() -> Self {
        Self { zoom: 1.0, pan: Vec2::ZERO, pending: 1.0 }
    }
}

const ZOOM_MAX: f32 = 24.0;

impl ZoomView {
    fn zoom_at(&mut self, view: Rect, at: Pos2, factor: f32) {
        let nz = (self.zoom * factor).clamp(1.0, ZOOM_MAX);
        let c = view.center() + self.pan;
        // Le point de l'image sous `at` reste sous `at`.
        self.pan = (c - at) * (nz / self.zoom) + at.to_vec2() - view.center().to_vec2();
        self.zoom = nz;
    }

    /// Boutons − / % / + / Ajuster (à placer dans une rangée de droite à gauche).
    fn bar(&mut self, ui: &mut egui::Ui) {
        let tip = "Molette : zoom à l'endroit de la souris.\nBouton du milieu (ou Espace + clic gauche) glissé : déplacer la vue.\nDouble-clic du milieu : vue entière.";
        if ui.add_enabled(self.zoom > 1.0, egui::Button::new("Ajuster")).on_hover_text("Revenir à la feuille entière.").clicked() {
            *self = Self::default();
        }
        if ui.button(" + ").on_hover_text(tip).clicked() {
            self.pending *= 1.5;
        }
        ui.label(RichText::new(format!("{:.0} %", self.zoom * 100.0)).color(MUTED)).on_hover_text(tip);
        if ui.add_enabled(self.zoom > 1.0, egui::Button::new(" − ")).on_hover_text(tip).clicked() {
            self.pending /= 1.5;
        }
        ui.label(RichText::new("🔍").color(MUTED)).on_hover_text(tip);
    }

    /// Réserve la vue, gère zoom et déplacement. Retourne (vue, rectangle de l'image à l'écran,
    /// réponse, déplacement en cours/possible : les clics ne doivent alors pas agir sur l'image).
    fn show(&mut self, ui: &mut egui::Ui, iw: f32, ih: f32) -> (Rect, Rect, egui::Response, bool) {
        let size = ui.available_size().max(Vec2::splat(10.0));
        let (view, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if self.pending != 1.0 {
            let f = self.pending;
            self.pending = 1.0;
            self.zoom_at(view, view.center(), f);
        }
        if let Some(h) = resp.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y + i.smooth_scroll_delta.x, i.zoom_delta()));
            let f = (scroll * 0.002).exp() * pinch;
            if (f - 1.0).abs() > 1e-4 {
                self.zoom_at(view, h, f);
            }
        }
        if resp.double_clicked_by(egui::PointerButton::Middle) {
            *self = Self::default();
        }
        let space = ui.input(|i| i.key_down(egui::Key::Space));
        let mut panning = space && resp.hovered() || resp.dragged_by(egui::PointerButton::Middle);
        if resp.dragged_by(egui::PointerButton::Middle) || (space && resp.dragged_by(egui::PointerButton::Primary)) {
            self.pan += resp.drag_delta();
            panning = true;
        }
        let base = (view.width() / iw).min(view.height() / ih).max(0.001);
        let img = Vec2::new(iw, ih) * base * self.zoom;
        // L'image ne peut pas sortir de la vue plus que nécessaire.
        let lim = ((img - view.size()) * 0.5).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-lim, lim);
        (view, Rect::from_center_size(view.center() + self.pan, img), resp, panning)
    }

    fn pan_cursor(ui: &egui::Ui, resp: &egui::Response, panning: bool) {
        if panning && (resp.hovered() || resp.dragged()) {
            let held = resp.dragged();
            ui.ctx().set_cursor_icon(if held { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Fichier glissé-déposé
        let dropped: Vec<_> = ctx.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect::<Vec<_>>()
        });
        if let Some(path) = dropped.first() {
            self.load(&ctx, path);
        }
        if let Some(path) = self.pending_open.take() {
            self.load(&ctx, &path);
        }
        let hovering_file = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let prev_hover = self.hover_obj.take();

        egui::Panel::left("params")
            .resizable(true)
            .default_size(390.0)
            .min_size(340.0)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin { left: 14, right: 10, top: 12, bottom: 4 }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.side_panel(ui));
            });
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(14, 6)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if self.dirty {
                        ui.spinner();
                        ui.label(RichText::new("Calcul…").color(ACCENT));
                    } else if matches!(self.project.as_ref().and_then(|p| p.pieces.as_ref()), Some(Ok(_))) {
                        ui.label(RichText::new("●").color(OK));
                    }
                    ui.label(RichText::new(&self.status).color(MUTED));
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(14))
            .show(ui, |ui| {
                if self.project.is_none() {
                    self.empty_state(ui);
                } else {
                    segmented(
                        ui,
                        &mut self.tab,
                        &[
                            (Tab::Photo, "①  Photo & feuille", "Vérifiez et ajustez les 4 coins de la feuille."),
                            (Tab::Contours, "②  Contours", "Contrôlez les objets détectés, mesurez une cote, ignorez des objets, corrigez-les au pinceau."),
                            (Tab::Vue3D, "③  Aperçu 3D", "Visualisez les pièces qui seront exportées."),
                        ],
                    );
                    ui.add_space(8.0);
                    match self.tab {
                        Tab::Photo => self.photo_view(ui),
                        Tab::Contours => self.contour_view(ui),
                        Tab::Vue3D => self.view3d(ui),
                    }
                }
                if hovering_file {
                    let r = ui.max_rect();
                    ui.painter().rect_filled(r, 12.0, Color32::from_rgba_unmultiplied(240, 152, 56, 40));
                    ui.painter().rect_stroke(r.shrink(4.0), 12.0, Stroke::new(2.5, ACCENT), egui::StrokeKind::Inside);
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Déposez la photo", FontId::proportional(26.0), ACCENT);
                }
            });

        if self.hover_obj != prev_hover {
            ctx.request_repaint();
        }
        // Recalcul différé quand les réglages changent.
        if self.s != self.applied && !self.dirty {
            self.dirty = true;
            self.last_change = Instant::now();
        }
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        if self.dirty && self.project.is_some() {
            if self.last_change.elapsed() > Duration::from_millis(300) && !pointer_down {
                self.process(&ctx);
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }
}
