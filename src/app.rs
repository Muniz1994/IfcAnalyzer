use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use eframe::egui;
use egui::{Color32, RichText};
use egui_extras::{Column, TableBuilder};

use crate::ifc_parser::scan_folder;
use crate::models::{AppStats, IfcFileInfo};

// ── Sort column enum ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortColumn {
    #[default]
    FileName,
    IfcVersion,
    AppFullName,
    AppDeveloper,
    AppVersion,
    ViewDefinition,
    OriginatingSystem,
    Georef,
}

// ── Application state ────────────────────────────────────────────────────────

pub struct IfcAnalyzerApp {
    folder_path: Option<PathBuf>,
    files: Vec<IfcFileInfo>,
    stats: AppStats,
    scan_in_progress: bool,
    scan_rx: Option<Receiver<Vec<IfcFileInfo>>>,
    filter_text: String,
    sort_column: SortColumn,
    sort_ascending: bool,
    /// Index into the *filtered + sorted* row list
    selected_row: Option<usize>,
}

impl Default for IfcAnalyzerApp {
    fn default() -> Self {
        Self {
            folder_path: None,
            files: Vec::new(),
            stats: AppStats::default(),
            scan_in_progress: false,
            scan_rx: None,
            filter_text: String::new(),
            sort_column: SortColumn::default(),
            sort_ascending: true,
            selected_row: None,
        }
    }
}

impl IfcAnalyzerApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self::default()
    }

    // ── Scanning ─────────────────────────────────────────────────────────────

    fn trigger_scan(&mut self) {
        let Some(folder) = &self.folder_path else {
            return;
        };
        let folder = folder.clone();
        let (tx, rx) = mpsc::channel();
        self.scan_in_progress = true;
        self.scan_rx = Some(rx);
        self.selected_row = None;
        std::thread::spawn(move || {
            let files = scan_folder(&folder);
            let _ = tx.send(files);
        });
    }

    // ── Filtering + Sorting ───────────────────────────────────────────────────

    fn visible_indices(&self) -> Vec<usize> {
        let filter = self.filter_text.to_lowercase();
        let mut indices: Vec<usize> = self
            .files
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                if filter.is_empty() {
                    return true;
                }
                f.file_name.to_lowercase().contains(&filter)
                    || f.ifc_version.to_lowercase().contains(&filter)
                    || f.application_full_name.to_lowercase().contains(&filter)
                    || f.application_developer.to_lowercase().contains(&filter)
                    || f.view_definition.to_lowercase().contains(&filter)
                    || f.originating_system.to_lowercase().contains(&filter)
            })
            .map(|(i, _)| i)
            .collect();

        let col = self.sort_column;
        let asc = self.sort_ascending;
        indices.sort_by(|&a, &b| {
            let fa = &self.files[a];
            let fb = &self.files[b];
            let ord = match col {
                SortColumn::FileName => fa.file_name.cmp(&fb.file_name),
                SortColumn::IfcVersion => fa.ifc_version.cmp(&fb.ifc_version),
                SortColumn::AppFullName => {
                    fa.application_full_name.cmp(&fb.application_full_name)
                }
                SortColumn::AppDeveloper => {
                    fa.application_developer.cmp(&fb.application_developer)
                }
                SortColumn::AppVersion => fa.application_version.cmp(&fb.application_version),
                SortColumn::ViewDefinition => fa.view_definition.cmp(&fb.view_definition),
                SortColumn::OriginatingSystem => {
                    fa.originating_system.cmp(&fb.originating_system)
                }
                SortColumn::Georef => fa.has_georeference.cmp(&fb.has_georeference),
            };
            if asc { ord } else { ord.reverse() }
        });
        indices
    }

    // ── CSV Export ────────────────────────────────────────────────────────────

    fn export_csv(&self) {
        let indices = self.visible_indices();
        let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV file", &["csv"])
            .set_file_name("ifc_analysis.csv")
            .save_file()
        else {
            return;
        };
        let mut csv = String::from(
            "File Name,Relative Path,IFC Version,Application,Developer,App Version,\
             View Definition (MVD),Originating System,Has Georeference,Error\n",
        );
        for idx in indices {
            let f = &self.files[idx];
            for field in &[
                f.file_name.as_str(),
                f.relative_path.as_str(),
                f.ifc_version.as_str(),
                f.application_full_name.as_str(),
                f.application_developer.as_str(),
                f.application_version.as_str(),
                f.view_definition.as_str(),
                f.originating_system.as_str(),
            ] {
                csv.push_str(&csv_escape(field));
                csv.push(',');
            }
            csv.push_str(if f.has_georeference { "Yes" } else { "No" });
            csv.push(',');
            csv.push_str(&csv_escape(f.error.as_deref().unwrap_or("")));
            csv.push('\n');
        }
        let _ = std::fs::write(path, csv);
    }
}

fn csv_escape(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

// ── eframe::App implementation ───────────────────────────────────────────────

impl eframe::App for IfcAnalyzerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Poll background scan
        if self.scan_in_progress {
            if let Some(rx) = &self.scan_rx {
                if let Ok(files) = rx.try_recv() {
                    self.stats = AppStats::from_files(&files);
                    self.files = files;
                    self.scan_in_progress = false;
                    self.scan_rx = None;
                }
            }
            ui.ctx().request_repaint();
        }

        // ── Top panel: toolbar ───────────────────────────────────────────────
        #[allow(deprecated)]
        egui::TopBottomPanel::top("toolbar").show_inside(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("📂  Select Folder").clicked() {
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        self.folder_path = Some(path);
                        self.trigger_scan();
                    }
                }
                if let Some(folder) = &self.folder_path {
                    ui.separator();
                    let label = folder.to_string_lossy();
                    // Limit path width to prevent toolbar overflow
                    ui.scope(|ui| {
                        let max_w = (ui.available_width() - 200.0).max(60.0).min(480.0);
                        ui.set_max_width(max_w);
                        ui.add(egui::Label::new(&*label).truncate()).on_hover_text(&*label);
                    });
                    ui.separator();
                    if ui.add_enabled(!self.scan_in_progress, egui::Button::new("🔄  Refresh")).clicked() {
                        self.trigger_scan();
                    }
                    ui.separator();
                    if ui.add_enabled(!self.files.is_empty(), egui::Button::new("💾  Export CSV")).clicked() {
                        self.export_csv();
                    }
                }
                if self.scan_in_progress {
                    ui.separator();
                    ui.spinner();
                    ui.label("Scanning…");
                }
            });
            ui.add_space(4.0);
        });

        // ── Right panel: file details ────────────────────────────────────────
        let visible = self.visible_indices();
        let mut close_detail = false;

        if self.selected_row.is_some() {
            #[allow(deprecated)]
            egui::SidePanel::right("detail_panel")
                .min_size(300.0)
                .resizable(true)
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.heading("📋  File Details");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✖").clicked() {
                                close_detail = true;
                            }
                        });
                    });
                    ui.separator();
                    if let Some(sel) = self.selected_row {
                        if let Some(&idx) = visible.get(sel) {
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                show_detail(ui, &self.files[idx]);
                            });
                        }
                    }
                });
        }

        if close_detail {
            self.selected_row = None;
        }

        // ── Central panel ────────────────────────────────────────────────────
        #[allow(deprecated)]
        egui::CentralPanel::default().show_inside(ui, |ui| {
            // Dashboard
            egui::CollapsingHeader::new("📊  Dashboard")
                .default_open(true)
                .show(ui, |ui| {
                    show_dashboard(ui, &self.stats);
                });

            ui.separator();

            // Filter + count bar
            ui.horizontal(|ui| {
                ui.label("🔍");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.filter_text)
                        .hint_text("Filter files…")
                        .desired_width(220.0),
                );
                if r.changed() {
                    self.selected_row = None;
                }
                if !self.filter_text.is_empty() && ui.small_button("✖").clicked() {
                    self.filter_text.clear();
                    self.selected_row = None;
                }
                ui.separator();
                let vis = self.visible_indices();
                ui.label(format!("{} / {} files", vis.len(), self.files.len()));
            });

            ui.separator();

            // Empty state
            if self.files.is_empty() {
                let msg = if self.scan_in_progress {
                    "Scanning files…"
                } else {
                    "📂  Select a folder to analyze IFC files"
                };
                ui.centered_and_justified(|ui| {
                    ui.label(RichText::new(msg).size(18.0).color(Color32::GRAY));
                });
                return;
            }

            // ── Table ────────────────────────────────────────────────────────
            let available_h = ui.available_height();
            let visible = self.visible_indices();

            // Capture values needed inside closures (avoids borrow conflicts)
            let files_ref = &self.files;
            let selected_row = self.selected_row;
            let sort_col = self.sort_column;
            let sort_asc = self.sort_ascending;

            let mut sort_change: Option<SortColumn> = None;
            let mut new_selection: Option<Option<usize>> = None;

            let col_defs: &[(&str, SortColumn, f32)] = &[
                ("File Name",              SortColumn::FileName,          200.0),
                ("IFC Version",            SortColumn::IfcVersion,         80.0),
                ("Application",            SortColumn::AppFullName,       160.0),
                ("Developer",              SortColumn::AppDeveloper,      120.0),
                ("App Version",            SortColumn::AppVersion,         80.0),
                ("View Definition (MVD)",  SortColumn::ViewDefinition,    170.0),
                ("Originating System",     SortColumn::OriginatingSystem, 160.0),
                ("Georef",                 SortColumn::Georef,             55.0),
            ];

            // Minimum content width = sum of initial column widths
            let min_table_w: f32 = col_defs.iter().map(|(_, _, w)| w).sum::<f32>() + 24.0;

            // Horizontal scroll so columns never get clipped
            egui::ScrollArea::horizontal()
                .id_salt("table_hscroll")
                .show(ui, |ui| {
                    ui.set_min_width(min_table_w);

                    let mut builder = TableBuilder::new(ui)
                        .striped(true)
                        .resizable(true)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .min_scrolled_height(0.0)
                        .max_scroll_height(available_h);

                    for (_, _, w) in col_defs {
                        builder = builder.column(Column::initial(*w).at_least(40.0));
                    }

                    builder
                        .header(24.0, |mut header| {
                            for (label, sc, _) in col_defs {
                                let sc = *sc;
                                header.col(|ui| {
                                    let is_active = sort_col == sc;
                                    let btn_txt = if is_active {
                                        format!("{} {}", label, if sort_asc { "▲" } else { "▼" })
                                    } else {
                                        label.to_string()
                                    };
                                    if ui.button(btn_txt).clicked() {
                                        sort_change = Some(sc);
                                    }
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(20.0, visible.len(), |mut row| {
                                let row_idx = row.index();
                                let file_idx = visible[row_idx];
                                let f = &files_ref[file_idx];
                                let is_sel = selected_row == Some(row_idx);

                                row.set_selected(is_sel);

                                // File Name – clickable for selection
                                row.col(|ui| {
                                    let resp = ui.selectable_label(is_sel, &f.file_name);
                                    if resp.clicked() {
                                        new_selection =
                                            Some(if is_sel { None } else { Some(row_idx) });
                                    }
                                    if f.error.is_some() {
                                        resp.on_hover_text("⚠  This file has a parse error");
                                    }
                                });

                                row.col(|ui| { ui.label(&f.ifc_version); });
                                row.col(|ui| { ui.label(&f.application_full_name); });
                                row.col(|ui| { ui.label(&f.application_developer); });
                                row.col(|ui| { ui.label(&f.application_version); });
                                row.col(|ui| { ui.label(&f.view_definition); });
                                row.col(|ui| { ui.label(&f.originating_system); });

                                // Georeference indicator
                                row.col(|ui| {
                                    if f.has_georeference {
                                        ui.colored_label(Color32::from_rgb(50, 180, 70), "✓");
                                    } else {
                                        ui.label(RichText::new("—").color(Color32::GRAY));
                                    }
                                });
                            });
                        });
                }); // end ScrollArea::horizontal

            // Apply deferred mutations (avoids borrow-during-closure issues)
            if let Some(new_col) = sort_change {
                if sort_col == new_col {
                    self.sort_ascending = !sort_asc;
                } else {
                    self.sort_column = new_col;
                    self.sort_ascending = true;
                }
                self.selected_row = None;
            }
            if let Some(sel) = new_selection {
                self.selected_row = sel;
            }
        });
    }
}

// ── Detail panel ─────────────────────────────────────────────────────────────

fn show_detail(ui: &mut egui::Ui, f: &IfcFileInfo) {
    detail_field(ui, "File Name", &f.file_name);
    detail_field(ui, "Full Path", &f.file_path);
    detail_field(ui, "Relative Path", &f.relative_path);

    ui.separator();
    detail_field(ui, "IFC Version", &f.ifc_version);
    detail_field(ui, "View Definition (MVD)", &f.view_definition);
    detail_field(ui, "Originating System", &f.originating_system);

    ui.separator();
    detail_field(ui, "Application Full Name", &f.application_full_name);
    detail_field(ui, "Application Developer", &f.application_developer);
    detail_field(ui, "Application Version", &f.application_version);
    detail_field(ui, "Application Identifier", &f.application_identifier);

    ui.separator();
    ui.label(RichText::new("Has Georeference").strong());
    if f.has_georeference {
        ui.label(RichText::new("Yes ✓").color(Color32::from_rgb(50, 180, 70)));
    } else {
        ui.label("No");
    }

    if let Some(err) = &f.error {
        ui.separator();
        ui.label(RichText::new("Parse Error:").strong().color(Color32::RED));
        ui.label(RichText::new(err).color(Color32::RED));
    }
}

fn detail_field(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.label(RichText::new(label).strong());
    ui.add(
        egui::Label::new(if value.is_empty() { "—" } else { value })
            .wrap(),
    );
    ui.add_space(3.0);
}

// ── Dashboard ─────────────────────────────────────────────────────────────────

fn show_dashboard(ui: &mut egui::Ui, stats: &AppStats) {
    if stats.total == 0 {
        ui.label(RichText::new("No files loaded yet.").color(Color32::GRAY));
        return;
    }

    // 1. Capture the true window width BEFORE the scroll area gives it infinity
    let true_available_width = ui.available_width();

    egui::ScrollArea::horizontal()
        .id_salt("dashboard_hscroll")
        .show(ui, |ui| {
            // 2. Force the inner UI to not exceed the captured width
            ui.set_max_width(true_available_width);

            // Pre-compute chart data before any UI allocations
            let geo_pct = stats.with_georeference * 100 / stats.total.max(1);
            let no_geo = stats.total - stats.with_georeference;
            let err_col = if stats.error_count > 0 {
                Color32::from_rgb(220, 70, 50)
            } else {
                Color32::GRAY
            };

            let mut version_items: Vec<(String, usize, Color32)> = stats
                .version_counts
                .iter()
                .map(|(k, &v)| (k.clone(), v, version_color(k)))
                .collect();
            version_items.sort_by(|a, b| b.1.cmp(&a.1));
            let version_max = version_items.iter().map(|(_, c, _)| *c).max().unwrap_or(1);

            let mut app_items: Vec<(String, usize)> = stats
                .app_counts
                .iter()
                .map(|(k, &v)| (k.clone(), v))
                .collect();
            app_items.sort_by(|a, b| b.1.cmp(&a.1));
            let app_items: Vec<_> = app_items.into_iter().take(8).collect();
            let app_max = app_items.first().map(|(_, c)| *c).unwrap_or(1);

            // ── Row 1: Stat cards (wrapped so they don't overflow on narrow windows) ──
            ui.horizontal_wrapped(|ui| {
                stat_card(
                    ui,
                    "Total Files",
                    &stats.total.to_string(),
                    Color32::from_rgb(70, 130, 220),
                );
                ui.add_space(6.0);
                stat_card(
                    ui,
                    &format!("Georef  {}%", geo_pct),
                    &stats.with_georeference.to_string(),
                    Color32::from_rgb(50, 180, 80),
                );
                ui.add_space(6.0);
                stat_card(
                    ui,
                    "No Georef",
                    &no_geo.to_string(),
                    Color32::from_rgb(180, 120, 40),
                );
                ui.add_space(6.0);
                stat_card(ui, "Parse Errors", &stats.error_count.to_string(), err_col);
            });

            ui.add_space(10.0);

            // ── Row 2: Georeference progress bar (full width) ─────────────────────────
            {
                let pct = stats.with_georeference as f32 / stats.total as f32;
                ui.label(RichText::new("Georeference Coverage").strong().size(12.0));
                let bw = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(egui::vec2(bw, 22.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 4.0, Color32::from_gray(50));
                let fw = (rect.width() * pct).max(if stats.with_georeference > 0 { 4.0 } else { 0.0 });
                if fw > 0.0 {
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(rect.left_top(), egui::vec2(fw, rect.height())),
                        4.0,
                        Color32::from_rgb(50, 180, 80),
                    );
                }
                let overlay = format!(
                    "✓ {} georef   ✗ {} without   {:.0}%",
                    stats.with_georeference,
                    no_geo,
                    pct * 100.0,
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    &overlay,
                    egui::FontId::proportional(11.5),
                    Color32::WHITE,
                );
            }

            ui.add_space(10.0);

            // ── Row 3: Charts stacked vertically so they cannot widen the panel ─────
            ui.separator();
            ui.label(RichText::new("IFC Versions").strong().size(12.0));
            ui.add_space(4.0);
            if version_items.is_empty() {
                ui.label(RichText::new("No data").color(Color32::GRAY));
            } else {
                for (ver, count, color) in &version_items {
                    draw_bar(ui, ver, *count, version_max, *color);
                }
            }

            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new("Top Applications").strong().size(12.0));
            ui.add_space(4.0);
            if app_items.is_empty() {
                ui.label(RichText::new("No data").color(Color32::GRAY));
            } else {
                for (i, (app, count)) in app_items.iter().enumerate() {
                    draw_bar(ui, app, *count, app_max, hue_color(i as f32 * 45.0));
                }
            }
        });
}

/// Draw a horizontal bar: label (right-aligned) | filled bar | count.
fn draw_bar(ui: &mut egui::Ui, label: &str, value: usize, max: usize, color: Color32) {
    let available_w = ui.available_width();
    if available_w < 50.0 {
        return;
    }
    let bar_h = 20.0;
    let label_w = (available_w * 0.42).clamp(40.0, 160.0);
    let count_w = 32.0;
    let bar_w = (available_w - label_w - count_w - 8.0).max(10.0);

    ui.horizontal(|ui| {
        ui.set_min_height(bar_h);

        // Right-aligned truncated label
        let display = truncate_str(label, 22);
        let (lrect, _) =
            ui.allocate_exact_size(egui::vec2(label_w, bar_h), egui::Sense::hover());
        ui.painter().text(
            lrect.right_center() - egui::vec2(3.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            &display,
            egui::FontId::proportional(11.0),
            ui.visuals().text_color(),
        );

        ui.add_space(4.0);

        // Bar track
        let (brect, _) =
            ui.allocate_exact_size(egui::vec2(bar_w, bar_h - 6.0), egui::Sense::hover());
        ui.painter().rect_filled(brect, 3.0, Color32::from_gray(48));
        // Fill
        if value > 0 && max > 0 {
            let fill_w = (bar_w * value as f32 / max as f32).max(3.0);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(brect.left_top(), egui::vec2(fill_w, brect.height())),
                3.0,
                color,
            );
        }

        // Count
        ui.add_space(2.0);
        ui.label(RichText::new(value.to_string()).size(11.0).weak());
    });
}

/// Truncate a string to `max_chars` chars, appending '…' if needed.
fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut count = 0;
    for c in s.chars() {
        if count >= max_chars {
            out.push('…');
            return out;
        }
        out.push(c);
        count += 1;
    }
    out
}

fn stat_card(ui: &mut egui::Ui, title: &str, value: &str, color: egui::Color32) {
    // A Frame naturally shrinks to fit its contents unless told otherwise
    egui::Frame::window(&ui.style())
        .inner_margin(8.0)
        .show(ui, |ui| {
            // Use Align::Min so the text layout doesn't stretch the frame
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.colored_label(color, title);
                ui.heading(value);
            });
        });
}

fn version_color(ver: &str) -> Color32 {
    let upper = ver.to_uppercase();
    if upper.starts_with("IFC4X3") || upper.starts_with("IFC4_3") {
        Color32::from_rgb(150, 80, 220)
    } else if upper.starts_with("IFC4") {
        Color32::from_rgb(60, 140, 220)
    } else if upper.starts_with("IFC2X3") || upper.starts_with("IFC2_X3") {
        Color32::from_rgb(50, 180, 120)
    } else {
        Color32::from_rgb(160, 160, 160)
    }
}

/// Convert a hue angle (0–360°) to an RGB colour with S=0.65, V=0.85.
fn hue_color(hue_deg: f32) -> Color32 {
    let h = hue_deg % 360.0;
    let (s, v) = (0.65_f32, 0.85_f32);
    let hi = (h / 60.0).floor() as i32 % 6;
    let f = h / 60.0 - (h / 60.0).floor();
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match hi {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}
