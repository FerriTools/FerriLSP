//! Clean, zero-dependency native egui Markdown renderer for FerriLSP.
//! Renders headings (#, ##, ###), bullet lists, Markdown tables (`egui::Grid`),
//! fenced code blocks (with syntax highlighting), inline **bold**, `code`, and clickable links.

use eframe::egui::{self, Color32, FontFamily, FontId, Frame, Margin, RichText, Stroke, TextFormat};

use crate::brand_icon::RUST_ORANGE;
use crate::highlight::{highlight_bash, highlight_json, highlight_yaml};

const C_TEXT: Color32 = Color32::from_rgb(225, 220, 215);
const C_BOLD: Color32 = Color32::from_rgb(248, 244, 240);
const C_H1: Color32 = Color32::from_rgb(252, 246, 240);
const C_H2: Color32 = Color32::from_rgb(255, 168, 120);
const C_CODE_FG: Color32 = Color32::from_rgb(125, 211, 252);
const C_CODE_BG: Color32 = Color32::from_rgb(36, 36, 36);
const C_LINK: Color32 = Color32::from_rgb(96, 185, 250);
const C_MUTED: Color32 = Color32::from_rgb(160, 154, 148);

pub fn render_markdown(ui: &mut egui::Ui, md: &str) {
    let lines: Vec<&str> = md.lines().collect();
    let mut i = 0usize;
    let mut table_id = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        if trimmed.is_empty() {
            ui.add_space(6.0);
            i += 1;
            continue;
        }

        // Fenced code block ```lang ... ```
        if let Some(lang_tag) = trimmed.strip_prefix("```") {
            let lang = lang_tag.trim().to_lowercase();
            i += 1;
            let mut code_lines = Vec::new();
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                code_lines.push(lines[i]);
                i += 1;
            }
            if i < lines.len() {
                i += 1; // skip closing ```
            }
            let code_text = code_lines.join("\n");
            Frame::NONE
                .fill(Color32::from_rgb(16, 16, 16))
                .corner_radius(7.0)
                .inner_margin(Margin::symmetric(12, 10))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 44, 44)))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let job = match lang.as_str() {
                        "json" => highlight_json(&code_text),
                        "yaml" | "yml" => highlight_yaml(&code_text),
                        "sh" | "bash" | "shell" => highlight_bash(&code_text),
                        _ => {
                            let mut j = egui::text::LayoutJob::default();
                            j.append(
                                &code_text,
                                0.0,
                                TextFormat {
                                    font_id: FontId::new(12.5, FontFamily::Monospace),
                                    color: Color32::from_rgb(169, 240, 200),
                                    ..Default::default()
                                },
                            );
                            j
                        }
                    };
                    ui.label(job);
                });
            ui.add_space(8.0);
            continue;
        }

        // Markdown table: | col1 | col2 | followed by | --- | --- |
        if trimmed.starts_with('|')
            && i + 1 < lines.len()
            && lines[i + 1].trim().starts_with('|')
            && lines[i + 1].contains("---")
        {
            let header_cells = split_table_row(trimmed);
            i += 2; // skip header + separator
            let mut rows = Vec::new();
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(split_table_row(lines[i].trim()));
                i += 1;
            }
            table_id += 1;
            Frame::NONE
                .fill(Color32::from_rgb(18, 18, 18))
                .corner_radius(7.0)
                .inner_margin(Margin::same(10))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(44, 44, 44)))
                .show(ui, |ui| {
                    egui::Grid::new(("md_table", table_id))
                        .num_columns(header_cells.len().max(1))
                        .striped(true)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            for cell in &header_cells {
                                ui.label(RichText::new(cell).strong().size(12.5).color(C_H2));
                            }
                            ui.end_row();
                            for row in &rows {
                                for cell in row {
                                    ui.label(inline_layout_job(cell, 12.0));
                                }
                                ui.end_row();
                            }
                        });
                });
            ui.add_space(10.0);
            continue;
        }

        // Headings
        if let Some(h1) = trimmed.strip_prefix("# ") {
            ui.add_space(4.0);
            ui.label(RichText::new(h1).strong().size(24.0).color(C_H1));
            let rect = ui.available_rect_before_wrap();
            ui.painter().line_segment(
                [
                    egui::pos2(rect.left(), rect.top() + 2.0),
                    egui::pos2(rect.right(), rect.top() + 2.0),
                ],
                Stroke::new(1.2_f32, RUST_ORANGE),
            );
            ui.add_space(8.0);
            i += 1;
            continue;
        }
        if let Some(h2) = trimmed.strip_prefix("## ") {
            ui.add_space(12.0);
            ui.label(RichText::new(h2).strong().size(18.0).color(C_H2));
            ui.add_space(4.0);
            i += 1;
            continue;
        }
        if let Some(h3) = trimmed.strip_prefix("### ") {
            ui.add_space(8.0);
            ui.label(RichText::new(h3).strong().size(15.0).color(C_BOLD));
            ui.add_space(3.0);
            i += 1;
            continue;
        }

        // Bullet list item `- ...` (collects wrapped continuation lines)
        if let Some(first_part) = trimmed.strip_prefix("- ") {
            let mut item_text = first_part.to_string();
            i += 1;
            while i < lines.len() {
                let next = lines[i];
                let nt = next.trim();
                if nt.is_empty()
                    || nt.starts_with("- ")
                    || nt.starts_with('#')
                    || nt.starts_with("```")
                    || nt.starts_with('|')
                {
                    break;
                }
                item_text.push(' ');
                item_text.push_str(nt);
                i += 1;
            }
            ui.horizontal_top(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("•").strong().size(14.0).color(RUST_ORANGE));
                ui.label(inline_layout_job(&item_text, 13.0));
            });
            ui.add_space(4.0);
            continue;
        }

        // Regular paragraph (merge consecutive non-empty plain lines)
        let mut para = trimmed.to_string();
        i += 1;
        while i < lines.len() {
            let nt = lines[i].trim();
            if nt.is_empty()
                || nt.starts_with('#')
                || nt.starts_with("- ")
                || nt.starts_with("```")
                || nt.starts_with('|')
            {
                break;
            }
            para.push(' ');
            para.push_str(nt);
            i += 1;
        }
        ui.label(inline_layout_job(&para, 13.0));
        ui.add_space(6.0);
    }
}

fn split_table_row(line: &str) -> Vec<String> {
    line.trim_matches('|')
        .split('|')
        .map(|s| s.trim().to_string())
        .collect()
}

/// Parses inline **bold**, `code`, and [label](url) into a styled `LayoutJob`.
fn inline_layout_job(text: &str, font_size: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let normal = TextFormat {
        font_id: FontId::new(font_size, FontFamily::Proportional),
        color: C_TEXT,
        ..Default::default()
    };
    let bold = TextFormat {
        font_id: FontId::new(font_size, FontFamily::Proportional),
        color: C_BOLD,
        ..Default::default()
    };
    let code = TextFormat {
        font_id: FontId::new(font_size - 0.5, FontFamily::Monospace),
        color: C_CODE_FG,
        background: C_CODE_BG,
        ..Default::default()
    };
    let link = TextFormat {
        font_id: FontId::new(font_size, FontFamily::Proportional),
        color: C_LINK,
        underline: Stroke::new(1.0_f32, C_LINK),
        ..Default::default()
    };
    let muted = TextFormat {
        font_id: FontId::new(font_size - 1.0, FontFamily::Proportional),
        color: C_MUTED,
        ..Default::default()
    };

    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut plain_start = 0usize;

    let flush_plain = |job: &mut egui::text::LayoutJob, start: usize, end: usize| {
        if end > start {
            job.append(&text[start..end], 0.0, normal.clone());
        }
    };

    while i < bytes.len() {
        // Inline **bold**
        if text[i..].starts_with("**") {
            if let Some(end_rel) = text[i + 2..].find("**") {
                flush_plain(&mut job, plain_start, i);
                job.append(&text[i + 2..i + 2 + end_rel], 0.0, bold.clone());
                i = i + 2 + end_rel + 2;
                plain_start = i;
                continue;
            }
        }
        // Inline `code`
        if bytes[i] == b'`' {
            if let Some(end_rel) = text[i + 1..].find('`') {
                flush_plain(&mut job, plain_start, i);
                let inner = &text[i + 1..i + 1 + end_rel];
                job.append(&format!(" {} ", inner), 0.0, code.clone());
                i = i + 1 + end_rel + 1;
                plain_start = i;
                continue;
            }
        }
        // Inline [label](url)
        if bytes[i] == b'[' {
            if let Some(mid) = text[i + 1..].find("](") {
                let after_mid = i + 1 + mid + 2;
                if let Some(close) = text[after_mid..].find(')') {
                    flush_plain(&mut job, plain_start, i);
                    let label = &text[i + 1..i + 1 + mid];
                    let url = &text[after_mid..after_mid + close];
                    job.append(label, 0.0, link.clone());
                    if url.starts_with("http") {
                        job.append(&format!(" ({})", url), 0.0, muted.clone());
                    }
                    i = after_mid + close + 1;
                    plain_start = i;
                    continue;
                }
            }
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        i += ch.len_utf8();
    }

    flush_plain(&mut job, plain_start, bytes.len());
    job
}
