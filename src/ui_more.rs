// Included from ui_pages.rs: Clock, Profiles and General pages.

fn template_label(id: &str) -> &'static str {
    TEMPLATES.iter().find(|t| t.0 == id).map(|t| t.1).unwrap_or("Classic")
}

/// Font size in CSS pixels for a clock preview: the original app computes
/// `previewHeight * clock.fontSize / monitor.height` and clamps to 5 px.
fn live_clock_font_size(live_h: f32, c: &ClockSettings, monitor_height: u32) -> f32 {
    (live_h * c.font_size / monitor_height.max(1) as f32).max(5.0)
}

/// Draws all eight clock templates using the same em geometry as the original
/// CSS. Used by both the large live preview and every monitor mini preview.
fn clock_live_visual(g: &mut Gfx, live: Rect, m: &crate::monitors::MonitorInfo, c: &ClockSettings) {
    let fs0 = live_clock_font_size(live.h, c, m.height.max(1) as u32);
    let (hour, minute, second, ampm) = current_parts(c);
    let col = Col::parse(&c.color).unwrap_or(TEXT).with_a(c.opacity.clamp(0.10, 1.0));
    let cx = live.x + c.pos_x * live.w;
    let cy = live.y + c.pos_y * live.h;
    let now = Local::now();
    let weekday = now.format("%A").to_string();
    let month = now.format("%B").to_string();
    let date_full = format!("{weekday}, {month} {}", now.day());
    let weekday_short = weekday[..3].to_uppercase();
    let day_month = format!("{} {month}", now.day());
    let time_text = if c.show_seconds { format!("{hour}:{minute}:{second}") } else { format!("{hour}:{minute}") };
    let font = c.font_family.clone();
    let weight = c.font_weight;
    let sub = col.with_a(col.a * 0.72);
    match c.template_id() {
        "flip" => {
            // .clk-we-row: 1.333em slots, .0333em gap; AM/PM is bottom-left in the hour slot.
            let slot = fs0 * (4.0 / 3.0);
            let gap = fs0 * 0.033333;
            let mut groups = vec![hour.clone(), minute.clone()];
            if c.show_seconds { groups.push(second.clone()); }
            let total_w = groups.len() as f32 * slot + (groups.len() as f32 - 1.0) * gap;
            let date_extra = if c.show_date { fs0 * 0.035 + fs0 * 0.1 * 1.55 } else { 0.0 };
            let top = cy - (slot + date_extra) * 0.5;
            let x0 = cx - total_w * 0.5;
            for (i, txt) in groups.iter().enumerate() {
                let sx = x0 + i as f32 * (slot + gap);
                g.text_in(Rect::new(sx, top, slot, slot), txt, fs0, weight, col, 1, &font);
            }
            if !ampm.is_empty() {
                let asz = fs0 * 0.1;
                let ar = Rect::new(x0 + fs0 * 0.0652, top + slot - fs0 * 0.1568 - asz * 1.15, 160.0, asz * 1.15);
                g.text_in(ar, &ampm, asz, weight, col, 0, &font);
            }
            if c.show_date {
                let day_h = fs0 * 0.1 * 1.55;
                g.text_in(Rect::new(cx - slot, top + slot + fs0 * 0.035, slot * 2.0, day_h), &date_full, fs0 * 0.1, weight, sub, 1, &font);
            }
        }
        "classic" | "card" | "outline" => {
            // Shared time + optional .165em date; the card/outline variants
            // add their own padding and box around the same content column.
            let time_h = fs0 * 1.04;
            let date_h = fs0 * 0.165 * 1.35;
            let date_mt = fs0 * 0.165 * 0.06;
            let time_w = g.text_width(&time_text, fs0, weight, &font);
            let date_w = if c.show_date { g.text_width(&date_full, fs0 * 0.165, weight, &font) } else { 0.0 };
            let content_w = time_w.max(date_w);
            let content_h = time_h + if c.show_date { date_mt + date_h } else { 0.0 };
            let tpl = c.template_id();
            if tpl == "card" {
                let bw = content_w + fs0 * 0.6 + 2.0;
                let bh = content_h + fs0 * 0.4 + 2.0;
                let br = Rect::new(cx - bw * 0.5, cy - bh * 0.5, bw, bh);
                g.fill_round(br, fs0 * 0.22, Col::new(8.0 / 255.0, 10.0 / 255.0, 17.0 / 255.0, 0.56));
                g.stroke_round(br.inset(0.5, 0.5), fs0 * 0.22, Col::white(0.135), 1.0);
            } else if tpl == "outline" {
                let border = (fs0 * 0.022).max(1.0);
                let bw = content_w + fs0 * 0.68 + border * 2.0;
                let bh = content_h + fs0 * 0.48 + border * 2.0;
                let br = Rect::new(cx - bw * 0.5, cy - bh * 0.5, bw, bh);
                g.stroke_round(br.inset(border * 0.5, border * 0.5), fs0 * 0.24, col.with_a(col.a * 0.55), border);
            }
            let top = cy - content_h * 0.5;
            g.text_in(Rect::new(cx - content_w * 0.5, top, content_w, time_h), &time_text, fs0, weight, col, 1, &font);
            if c.show_date {
                g.text_in(Rect::new(cx - content_w * 0.5, top + time_h + date_mt, content_w, date_h), &date_full, fs0 * 0.165, weight, sub, 1, &font);
            }
        }
        "tiles" => {
            // .clk-tile is 1.24em x 1.62em at .66em font; colon .46em at .66em.
            let tile_fs = fs0 * 0.66;
            let tile_w = tile_fs * 1.24;
            let row_h = tile_fs * 1.62;
            let colon_w = tile_fs * 0.46;
            let mut parts = vec![hour.clone(), minute.clone()];
            if c.show_seconds { parts.push(second.clone()); }
            let ampm_fs = fs0 * 0.198;
            let ampm_w = if ampm.is_empty() { 0.0 } else { g.text_width(&ampm, ampm_fs, 600, &font) };
            let ampm_margin = if ampm.is_empty() { 0.0 } else { ampm_fs * 0.73 };
            let row_w = parts.len() as f32 * tile_w + (parts.len() as f32 - 1.0) * colon_w + ampm_margin + ampm_w;
            let date_h = fs0 * 0.155 * 1.55;
            let date_mt = fs0 * 0.277;
            let total_h = row_h + if c.show_date { date_mt + date_h } else { 0.0 };
            let row_top = cy - total_h * 0.5;
            let mut x = cx - row_w * 0.5;
            for (i, txt) in parts.iter().enumerate() {
                if i > 0 {
                    g.text_in(Rect::new(x, row_top, colon_w, row_h), ":", tile_fs, weight, col.with_a(col.a * 0.86), 1, &font);
                    x += colon_w;
                }
                let tr = Rect::new(x, row_top, tile_w, row_h);
                g.fill_round(tr, tile_fs * 0.2, Col::new(8.0 / 255.0, 10.0 / 255.0, 17.0 / 255.0, 0.62));
                g.stroke_round(tr.inset(0.5, 0.5), tile_fs * 0.2, Col::white(0.12), 1.0);
                g.text_in(tr, txt, tile_fs, weight, col, 1, &font);
                x += tile_w;
            }
            if !ampm.is_empty() {
                g.text_in(Rect::new(x + ampm_margin, row_top, ampm_w + 2.0, row_h), &ampm, ampm_fs, 600, col.with_a(col.a * 0.86), 0, &font);
            }
            if c.show_date {
                g.text_in(Rect::new(cx - tile_w * 3.0, row_top + row_h + date_mt, tile_w * 6.0, date_h), &date_full, fs0 * 0.155, weight, sub, 1, &font);
            }
        }
        "split" => {
            let time_h = fs0 * 1.04;
            let time_w = g.text_width(&time_text, fs0, weight, &font);
            let wd_fs = fs0 * 0.135;
            let day_fs = fs0 * 0.26;
            let wd_h = wd_fs * 1.45;
            let day_h = day_fs * 1.38;
            let side_gap = fs0 * 0.035;
            let side_h = wd_h + side_gap + day_h;
            let side_w = if c.show_date {
                g.text_width(&weekday, wd_fs, 600, &font).max(g.text_width(&day_month, day_fs, weight, &font))
            } else { 0.0 };
            let line_w = (fs0 * 0.014).max(1.5);
            let line_margin = fs0 * 0.22;
            let side_extra = if c.show_date { line_margin * 2.0 + line_w + side_w } else { 0.0 };
            let x0 = cx - (time_w + side_extra) * 0.5;
            g.text_in(Rect::new(x0, cy - time_h * 0.5, time_w, time_h), &time_text, fs0, weight, col, 0, &font);
            if c.show_date {
                let lx = x0 + time_w + line_margin;
                let lh = fs0 * 0.645;
                g.fill_round(Rect::new(lx, cy - lh * 0.5, line_w, lh), line_w * 0.5, col.with_a(col.a * 0.45));
                let sx = lx + line_w + line_margin;
                let side_top = cy - side_h * 0.5;
                g.text_in(Rect::new(sx, side_top, side_w + 2.0, wd_h), &weekday, wd_fs, 600, sub, 0, &font);
                g.text_in(Rect::new(sx, side_top + wd_h + side_gap, side_w + 2.0, day_h), &day_month, day_fs, weight, col, 0, &font);
            }
        }
        "poster" => {
            if !c.show_date {
                let time_h = fs0 * 1.04;
                let time_w = g.text_width(&time_text, fs0, weight, &font);
                g.text_in(Rect::new(cx - time_w * 0.5, cy - time_h * 0.5, time_w + 2.0, time_h), &time_text, fs0, weight, col, 0, &font);
            } else {
                let wd_fs = fs0 * 0.14;
                let date_fs = fs0 * 0.15;
                let wd_h = wd_fs * 1.45;
                let wd_mb = wd_fs * 0.143;
                let time_h = fs0 * 1.04;
                let date_h = date_fs * 1.55;
                let date_mt = date_fs * 0.333;
                let total_h = wd_h + wd_mb + time_h + date_mt + date_h;
                let top = cy - total_h * 0.5;
                g.text_c(cx, top + wd_h * 0.5, &weekday.to_uppercase(), wd_fs, 600, sub, &font);
                g.text_c(cx, top + wd_h + wd_mb + time_h * 0.5, &time_text, fs0, weight, col, &font);
                g.text_c(cx, top + wd_h + wd_mb + time_h + date_mt + date_h * 0.5, &day_month, date_fs, weight, sub, &font);
            }
        }
        "bar" => {
            let time_h = fs0 * 1.04;
            let wd_fs = fs0 * 0.135;
            let day_fs = fs0 * 0.155;
            let wd_h = wd_fs * 1.45;
            let day_h = day_fs * 1.55;
            let side_gap = fs0 * 0.025;
            let side_h = wd_h + side_gap + day_h;
            let time_w = g.text_width(&time_text, fs0, weight, &font);
            let side_w = if c.show_date {
                g.text_width(&weekday_short, wd_fs, 600, &font).max(g.text_width(&day_month, day_fs, weight, &font))
            } else { 0.0 };
            let line_w = fs0 * 0.012;
            let line_margin = fs0 * 0.24;
            let pad_x = fs0 * 0.32;
            let pad_y = fs0 * 0.17;
            let content_w = time_w + if c.show_date { line_w + line_margin * 2.0 + side_w } else { 0.0 };
            let bw = content_w + pad_x * 2.0 + 2.0;
            let bh = time_h + pad_y * 2.0 + 2.0;
            let br = Rect::new(cx - bw * 0.5, cy - bh * 0.5, bw, bh);
            g.fill_round(br, bh * 0.5, Col::new(8.0 / 255.0, 10.0 / 255.0, 17.0 / 255.0, 0.56));
            g.stroke_round(br.inset(0.5, 0.5), (bh - 1.0) * 0.5, Col::white(0.135), 1.0);
            let content_x = br.x + 1.0 + pad_x;
            let content_y = br.y + 1.0 + pad_y;
            g.text_in(Rect::new(content_x, content_y, time_w + 2.0, time_h), &time_text, fs0, weight, col, 0, &font);
            if c.show_date {
                let lx = content_x + time_w + line_margin;
                let lh = fs0 * 0.745;
                g.fill_round(Rect::new(lx, content_y + (time_h - lh) * 0.5, line_w.max(1.0), lh), line_w.max(1.0) * 0.5, col.with_a(col.a * 0.45));
                let sx = lx + line_w + line_margin;
                let side_top = content_y + (time_h - side_h) * 0.5;
                g.text_in(Rect::new(sx, side_top, side_w + 2.0, wd_h), &weekday_short, wd_fs, 600, sub, 0, &font);
                g.text_in(Rect::new(sx, side_top + wd_h + side_gap, side_w + 2.0, day_h), &day_month, day_fs, weight, col, 0, &font);
            }
        }
        _ => {}
    }
}

fn draw_clock_page(g: &mut Gfx, s: &mut UiState, w_log: f32, h_log: f32, oy: f32) -> f32 {
    let any_clock = foreground_clock_state(s).0;
    let pill = if any_clock { "Clock is live" } else { "Not on desktop yet" };
    let head_bottom = draw_head(
        g, s, oy, "Clock",
        &["Drawn natively with Direct2D. It repaints once a minute, or once a second when", "seconds are on, and stays click-through on your desktop."],
        Some(pill), if any_clock { MINT } else { MUTED },
    );
    let Some(monitor) = s.app.monitors.iter().find(|m| m.id == s.preview_monitor).cloned().or_else(|| s.app.monitors.first().cloned()) else {
        g.text_c(650.0, 300.0, "No display to preview", 16.0, 600, TEXT, UI_FONT);
        return h_log;
    };
    if s.preview_monitor != monitor.id {
        s.preview_monitor = monitor.id.clone();
    }
    let c = s.app.settings.clock.clone();
    let d = s.app.display(&monitor.id);
    let tpl = c.template_id().to_string();
    let top = head_bottom;

    // ---------- Left column: preview + position ----------
    let left_x = CONTENT_X;
    let left_w = s.page_w - 362.0 - 16.0;
    let stage_w = left_w - 2.0 - 36.0;
    let stage_h = (stage_w * monitor.height as f32 / monitor.width as f32).clamp(160.0, 330.0);
    let panel_h = 1.0 + 15.0 + 27.0 + 11.0 + stage_h + 11.0 + 17.25 + 13.0 + 1.0;
    let prev_panel = Rect::new(left_x, top, left_w, panel_h);
    s.panel(g, prev_panel, 18.0);
    s.hit_clip = Rect::new(prev_panel.x, prev_panel.y, prev_panel.w, prev_panel.h);
    let inner_x = prev_panel.x + 19.0;
    let inner_r = prev_panel.right() - 19.0;
    g.text(inner_x, prev_panel.y + 1.0 + 15.0 + 13.5, "Live preview", 11.0, 600, MUTED, UI_FONT);
    // Monitor chips (right aligned).
    let chip_h = 27.0;
    let mut chips: Vec<(String, String, bool, bool)> = Vec::new();
    for m in &s.app.monitors {
        chips.push((m.id.clone(), m.label.clone(), m.id == monitor.id, s.app.display(&m.id).clock_enabled));
    }
    let mut cws = Vec::new();
    for (_, label, _, live) in &chips {
        let mut w = 20.0 + g.text_width(label, 11.5, 550, UI_FONT);
        if *live { w += 6.0 + 5.0; }
        cws.push(w);
    }
    let total_cw: f32 = cws.iter().sum::<f32>() + 6.0 * (chips.len().saturating_sub(1)) as f32;
    let mut ccx = inner_r - total_cw;
    let ccy = prev_panel.y + 1.0 + 15.0 + 13.5;
    for (i, (id, label, active, live)) in chips.iter().enumerate() {
        let r = Rect::new(ccx, ccy - chip_h * 0.5, cws[i], chip_h);
        let hov = s.hover(r);
        g.fill_round(r, 13.5, Col::white(if *active { 0.13 } else if hov { 0.08 } else { 0.045 }));
        g.stroke_round(r.inset(0.5, 0.5), 13.0, Col::white(if *active { 0.20 } else { 0.09 }), 1.0);
        let tc = if *active { Col::white(1.0) } else if hov { TEXT } else { TEXT2 };
        g.text(r.x + 10.0, ccy, label, 11.5, 550, tc, UI_FONT);
        if *live {
            let dx = r.x + 10.0 + g.text_width(label, 11.5, 550, UI_FONT) + 6.0 + 2.5;
            g.fill_circle(dx, ccy, 5.5, Col::new(126.0 / 255.0, 226.0 / 255.0, 207.0 / 255.0, 0.14));
            g.fill_circle(dx, ccy, 2.4, MINT);
        }
        s.hit(r, Act::PreviewMonitor(id.clone()));
        ccx += cws[i] + 6.0;
    }
    // Stage background.
    let stage = Rect::new(inner_x, prev_panel.y + 1.0 + 15.0 + 27.0 + 11.0, stage_w, stage_h);
    let bg = d.backdrop.clone();
    let wp = if bg.is_some() { None } else { d.wallpaper.clone() };
    if let Some(b) = &bg {
        fill_backdrop(g, stage, 15.0, b);
    } else {
        g.fill_gradient_angle(stage, 15.0, Col::hex(0x0f1d33), Col::hex(0x231d3b), 140.0);
        if let Some(p) = &wp {
            if let Some(bmp) = s.images.get(g, p, stage.w.round() as u32, stage.h.round() as u32, 15.0) {
                draw_bitmap(g, &bmp, stage, 1.0);
            }
        }
    }
    // Soft shade over the preview image.
    g.fill_gradient_angle(Rect::new(stage.x, stage.y, stage.w, stage.h * 0.55), 15.0, Col::white(0.06), Col::white(0.0), 125.0);
    g.fill_gradient_angle(Rect::new(stage.x, stage.bottom() - stage.h * 0.35, stage.w, stage.h * 0.35), 15.0, Col::white(0.0), Col::new(0.0, 0.0, 0.0, 0.22), 180.0);
    // Live clock (clipped to the preview screen like the original overflow:hidden stage) and drag hint.
    g.push_clip(stage);
    clock_live_visual(g, stage, &monitor, &c);
    g.pop_clip();
    let hint = "Drag the clock to place it";
    let htw = g.text_width(hint, 10.5, 550, UI_FONT);
    let hw = 20.0 + 11.0 + 6.0 + htw;
    let hr = Rect::new(stage.x + (stage.w - hw) * 0.5, stage.bottom() - 10.0 - 24.0, hw, 24.0);
    g.fill_round(hr, 12.0, Col::new(6.0 / 255.0, 9.0 / 255.0, 17.0 / 255.0, 0.52));
    g.stroke_round(hr.inset(0.5, 0.5), 11.5, Col::white(0.12), 1.0);
    draw_icon(g, Icon::Move, Rect::new(hr.x + 10.0, hr.y + 6.5, 11.0, 11.0), Col::white(0.8), 1.6);
    g.text(hr.x + 10.0 + 11.0 + 6.0, hr.y + 12.0, hint, 10.5, 550, Col::white(0.8), UI_FONT);
    g.stroke_round(stage.inset(0.5, 0.5), 14.5, Col::white(0.12), 1.0);
    s.clock_preview_rect = stage;
    // Dragging starts on the clock.
    let zcx = stage.x + c.pos_x * stage.w;
    let zcy = stage.y + c.pos_y * stage.h;
    let drag_r = intersect(stage, Rect::new(zcx - stage.w * 0.34, zcy - stage.h * 0.38, stage.w * 0.68, stage.h * 0.76));
    s.hit_rect(drag_r, Act::Noop, Some(DragKind::ClockMove));

    // Foot.
    let shown_on: Vec<String> = s.app.monitors.iter().filter(|m| s.app.display(&m.id).clock_enabled).map(|m| m.label.clone()).collect();
    let status_text = if d.clock_enabled {
        format!("Shown on {}.", shown_on.join(" and "))
    } else if !shown_on.is_empty() {
        format!("Preview only on {}. The clock is on for {}.", monitor.label, shown_on.join(" and "))
    } else {
        "Preview only. Turn the clock on for a display in Displays.".to_string()
    };
    let foot_cy = stage.bottom() + 11.0 + 8.6;
    g.text(inner_x, foot_cy, &status_text, 11.5, 450, MUTED, UI_FONT);
    let pos_text = format!("x {}% · y {}%", (c.pos_x * 100.0).round() as i32, (c.pos_y * 100.0).round() as i32);
    g.text_w(inner_r, foot_cy, &pos_text, 11.5, 450, MUTED, UI_FONT);

    // Position card.
    let pos_card = Rect::new(left_x, prev_panel.bottom() + 14.0, left_w, 67.0);
    s.panel(g, pos_card, 18.0);
    s.hit_clip = Rect::new(pos_card.x, pos_card.y, pos_card.w, pos_card.h);
    g.text(pos_card.x + 19.0, pos_card.y + 13.0 + 8.25, &format!("Position on {}", monitor.label), 11.0, 600, MUTED, UI_FONT);
    g.text(pos_card.x + 19.0, pos_card.y + 13.0 + 16.5 + 2.0 + 10.0, &pos_text, 13.0, 550, TEXT, UI_FONT);
    let presets = ["Center", "Top left", "Top right", "Bottom left", "Bottom right"];
    let mut pws = Vec::new();
    for l in presets { pws.push(g.text_width(l, 11.5, 550, UI_FONT) + 18.0); }
    let total_pw: f32 = pws.iter().sum::<f32>() + 5.0 * 4.0;
    let mut px = pos_card.right() - 19.0 - total_pw;
    for (i, l) in presets.iter().enumerate() {
        let r = Rect::new(px, pos_card.y + pos_card.h * 0.5 - 14.5, pws[i], 29.0);
        s.button(g, r, l, BtnStyle::Ghost, true, Act::PosPreset(i as u8));
        px += pws[i] + 5.0;
    }

    // ---------- Right column: controls ----------
    let controls = Rect::new(CONTENT_X + left_w + 16.0, top, 362.0, (h_log - 142.0).max(320.0));
    s.panel(g, controls, 18.0);
    s.controls_rect = controls;
    let max_scroll = (s.controls_content_h - controls.h).max(0.0);
    if s.controls_scroll > max_scroll { s.controls_scroll = max_scroll; }
    g.push_clip(controls.inset(1.5, 1.5));
    s.hit_clip = controls.inset(1.5, 1.5);
    let cx = controls.x + 19.0;
    let cw = controls.w - 38.0;
    let doc_top = controls.y + 14.0;
    let mut y = doc_top - s.controls_scroll;
    let gtitle = |g: &mut Gfx, y: f32, t: &str| { g.text(cx, y + 8.6, t, 11.5, 650, TEXT, UI_FONT); };
    gtitle(g, y, "Layout");
    y += 17.0 + 9.0;
    // Template gallery.
    let col_gap = 8.0;
    let tw = (cw - col_gap * 2.0) / 3.0;
    let thumb_h = 54.0;
    let row_h = 84.0;
    for (i, (id, name, _)) in TEMPLATES.iter().enumerate() {
        let col = i % 3;
        let row = i / 3;
        let x = cx + col as f32 * (tw + col_gap);
        let ty = y + row as f32 * row_h;
        let active = *id == tpl;
        draw_template_thumb(g, Rect::new(x, ty, tw, thumb_h), id, active, g_title_font_family());
        let hov = s.hover(Rect::new(x, ty, tw, thumb_h + 22.0));
        let name_col = if active { Col::white(1.0) } else if hov { TEXT } else { MUTED };
        g.text_c(x + tw * 0.5, ty + thumb_h + 4.0 + 8.6, name, 11.0, if active { 650 } else { 550 }, name_col, UI_FONT);
        s.hit(Rect::new(x, ty, tw, thumb_h + 22.0), Act::PickTemplate(i));
    }
    y += 3.0 * row_h - 8.0 + 8.0;
    let hint = TEMPLATES.iter().find(|t| t.0 == tpl).map(|t| t.2).unwrap_or(TEMPLATES[1].2);
    let hlines = s.wrap_lines(g, hint, 11.0, 450, cw);
    for (i, l) in hlines.iter().enumerate() {
        g.text(cx, y + 8.25 + i as f32 * 16.5, l, 11.0, 450, MUTED, UI_FONT);
    }
    y += hlines.len() as f32 * 16.5;
    y += 11.0;
    g.fill_rect(Rect::new(cx, y, cw, 1.0), Col::white(0.075));
    y += 12.0;
    gtitle(g, y, "Time");
    y += 17.0 + 9.0;
    g.text(cx, y + 8.6, "Hour format", 11.5, 500, MUTED, UI_FONT);
    y += 17.0 + 5.0;
    let use24 = c.use_24h;
    let active_h = if use24 { 1 } else { 0 };
    s.segmented(g, cx, y, &["12-hour", "24-hour"], active_h, 12.0, |i| Act::SetHour24(i == 1));
    y += 36.0 + 10.0;
    // Toggle grid 2x2.
    let tog_col = (cw - 16.0) / 2.0;
    let rows = [
        [("Show seconds", ClockFlag::Seconds, c.show_seconds, false), ("AM / PM", ClockFlag::Ampm, c.show_ampm, c.use_24h)],
        [("Show date", ClockFlag::Date, c.show_date, false), ("Leading zero", ClockFlag::LeadingZero, c.leading_zero, c.use_24h)],
    ];
    for (ri, row) in rows.iter().enumerate() {
        for (ci, (label, flag, on, disabled)) in row.iter().enumerate() {
            let x = cx + ci as f32 * (tog_col + 16.0);
            let ry = y + ri as f32 * 34.0;
            let cy = ry + 15.0;
            let alpha = if *disabled { 0.4 } else { 1.0 };
            g.text(x, cy, label, 12.5, 500, TEXT.fade(alpha), UI_FONT);
            let sw = Rect::new(x + tog_col - 38.0, cy - 11.0, 38.0, 22.0);
            if *disabled {
                g.fill_round(sw, 11.0, Col::white(0.06));
                g.stroke_round(sw.inset(0.5, 0.5), 10.5, Col::white(0.06), 1.0);
                g.fill_circle(sw.x + 2.0 + 8.0, sw.y + 2.0 + 8.0, 8.0, Col::white(0.45));
            } else {
                s.switch(g, sw, *on, Act::ClockFlag(*flag));
            }
        }
    }
    y += 34.0 * 2.0 + 2.0;
    y += 11.0;
    g.fill_rect(Rect::new(cx, y, cw, 1.0), Col::white(0.075));
    y += 12.0;
    gtitle(g, y, "Type");
    y += 17.0 + 9.0;
    g.text(cx, y + 8.6, "Font", 11.5, 500, MUTED, UI_FONT);
    y += 17.0 + 5.0;
    let fs_r = Rect::new(cx, y, cw, 40.0);
    let fhov = s.hover(fs_r);
    g.fill_round(fs_r, 12.0, if fhov { Col::white(0.055) } else { Col::new(5.0 / 255.0, 8.0 / 255.0, 16.0 / 255.0, 0.32) });
    g.stroke_round(fs_r.inset(0.5, 0.5), 11.5, Col::white(if fhov { 0.22 } else { 0.11 }), 1.0);
    let fam = c.font_family.clone();
    let sample = if c.use_24h { "23:59" } else { "12:59" };
    let swid = g.text_width(sample, 13.0, c.font_weight, &fam);
    let chev_r = Rect::new(fs_r.right() - 12.0 - 14.0, fs_r.y + 13.0, 14.0, 14.0);
    draw_icon(g, Icon::ChevronDown, chev_r, MUTED, 1.8);
    g.text_in(Rect::new(fs_r.x + 12.0, fs_r.y, fs_r.w - 24.0 - swid - 24.0, fs_r.h), &fam, 16.0, 500, TEXT, 0, &fam);
    g.text_in(Rect::new(chev_r.x - 10.0 - swid - 4.0, fs_r.y, swid + 4.0, fs_r.h), sample, 13.0, c.font_weight, TEXT2.with_a(0.65), 2, &fam);
    s.hit(fs_r, Act::OpenFontPicker);
    y += 40.0 + 9.0;
    // Weight segmented (wide).
    g.text(cx, y + 8.6, "Weight", 11.5, 500, MUTED, UI_FONT);
    y += 17.0 + 5.0;
    let wr = Rect::new(cx, y, cw, 36.0);
    g.fill_round(wr, 11.0, Col::new(0.0, 0.0, 0.0, 0.24));
    g.stroke_round(wr.inset(0.5, 0.5), 10.5, Col::white(0.07), 1.0);
    let ww = (cw - 8.0 - 6.0) / 4.0;
    for (i, (val, label)) in WEIGHTS.iter().enumerate() {
        let br = Rect::new(wr.x + 4.0 + i as f32 * (ww + 2.0), wr.y + 4.0, ww, 28.0);
        let active = c.font_weight == *val;
        let hov = s.hover(br);
        if active {
            g.fill_round_vgrad(br, 8.0, Col::white(0.17), Col::white(0.09));
            g.stroke_round(br.inset(0.5, 0.5), 7.5, Col::white(0.10), 1.0);
            g.text_c(br.x + br.w * 0.5, br.y + 14.0, label, 12.0, *val, Col::white(1.0), UI_FONT);
        } else {
            if hov { g.fill_round(br, 8.0, Col::white(0.04)); }
            g.text_c(br.x + br.w * 0.5, br.y + 14.0, label, 12.0, *val, if hov { TEXT } else { TEXT2 }, UI_FONT);
        }
        s.hit(br, Act::Weight(*val));
    }
    y += 36.0 + 10.0;
    // Size.
    let size_txt = format!("{} px", c.font_size.round() as i32);
    g.text(cx, y + 8.6, "Size", 11.5, 500, MUTED, UI_FONT);
    let sbw = g.text_width(&size_txt, 11.0, 600, UI_FONT) + 14.0;
    let sbr = Rect::new(cx + cw - sbw, y - 1.0, sbw, 19.0);
    g.fill_round(sbr, 7.0, Col::white(0.06));
    g.stroke_round(sbr.inset(0.5, 0.5), 6.5, Col::white(0.07), 1.0);
    g.text_c(sbr.x + sbr.w * 0.5, y + 8.5, &size_txt, 11.0, 600, TEXT2, UI_FONT);
    y += 17.0 + 5.0;
    let strack = Rect::new(cx, y + 8.0, cw, 5.0);
    s.size_track = strack;
    s.slider(g, strack, c.font_size, 60.0, 720.0);
    s.hit_rect(Rect::new(cx, y, cw, 20.0), Act::Noop, Some(DragKind::FontSize));
    y += 20.0;
    y += 11.0;
    g.fill_rect(Rect::new(cx, y, cw, 1.0), Col::white(0.075));
    y += 12.0;
    gtitle(g, y, "Colour");
    y += 17.0 + 9.0;
    g.text(cx, y + 8.6, "Text colour", 11.5, 500, MUTED, UI_FONT);
    y += 17.0 + 5.0;
    let mut sx = cx;
    let cur_color = c.color.to_uppercase();
    for (i, (name, hex)) in COLOR_PRESETS.iter().enumerate() {
        let r = Rect::new(sx, y, 26.0, 26.0);
        let hov = s.hover(r);
        let active = cur_color.eq_ignore_ascii_case(hex);
        g.fill_circle(r.x + 13.0, r.y + 13.0, 12.0, Col::parse(hex).unwrap_or(TEXT));
        if active {
            g.stroke_circle(r.x + 13.0, r.y + 13.0, 14.2, Col::white(0.95), 2.0);
        } else if hov {
            g.stroke_circle(r.x + 13.0, r.y + 13.0, 13.5, Col::white(0.4), 1.5);
        }
        s.hit(r, Act::ClockColorPreset(i));
        let _ = name;
        sx += 26.0 + 9.0;
    }
    // Custom colour chip.
    let cr = Rect::new(sx, y, 26.0, 26.0);
    let is_preset = COLOR_PRESETS.iter().any(|p| p.1.eq_ignore_ascii_case(&cur_color));
    g.fill_circle(cr.x + 13.0, cr.y + 13.0, 12.0, Col::parse(&cur_color).unwrap_or(TEXT));
    g.stroke_circle(cr.x + 13.0, cr.y + 13.0, 13.2, if is_preset { Col::white(0.25) } else { Col::white(0.95) }, if is_preset { 1.2 } else { 2.0 });
    s.hit(cr, Act::ClockColorCustom);
    sx += 26.0 + 10.0;
    g.text(sx, y + 13.0, &cur_color, 11.0, 600, MUTED, UI_FONT);
    y += 26.0 + 10.0;
    // Opacity.
    let op_txt = format!("{}%", (c.opacity * 100.0).round() as i32);
    g.text(cx, y + 8.6, "Opacity", 11.5, 500, MUTED, UI_FONT);
    let obw = g.text_width(&op_txt, 11.0, 600, UI_FONT) + 14.0;
    let obr = Rect::new(cx + cw - obw, y - 1.0, obw, 19.0);
    g.fill_round(obr, 7.0, Col::white(0.06));
    g.stroke_round(obr.inset(0.5, 0.5), 6.5, Col::white(0.07), 1.0);
    g.text_c(obr.x + obr.w * 0.5, y + 8.5, &op_txt, 11.0, 600, TEXT2, UI_FONT);
    y += 17.0 + 5.0;
    let otrack = Rect::new(cx, y + 8.0, cw, 5.0);
    s.opacity_track = otrack;
    s.slider(g, otrack, c.opacity, 0.10, 1.0);
    s.hit_rect(Rect::new(cx, y, cw, 20.0), Act::Noop, Some(DragKind::Opacity));
    y += 20.0;
    // Document height (undo scroll) for wheel clamping.
    s.controls_content_h = (y + s.controls_scroll) - doc_top + 30.0;
    g.pop_clip();
    s.hit_clip = Rect::new(SIDEBAR_W, 0.0, w_log - SIDEBAR_W, h_log);
    let bottom = pos_card.bottom().max(controls.bottom());
    bottom.max(h_log) + 24.0
}

fn g_title_font_family() -> &'static str {
    UI_FONT
}

fn draw_template_thumb(g: &mut Gfx, r: Rect, id: &str, active: bool, _family: &str) {
    let hov = false;
    let _ = hov;
    // Blue-violet glass tile backdrop.
    match id {
        "flip" => {
            // Pure black wallpaper with grey Arial digits, like the original
            // Wallpaper Engine template thumbnail.
            g.fill_round(r, 12.0, Col::hex(0x000000));
        }
        _ => {
            g.fill_gradient_angle(r, 12.0, Col::hex(0x243a70), Col::hex(0x352a74), 150.0);
            g.fill_round(Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, 1.0), 0.5, Col::white(0.18));
        }
    }
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    match id {
        "flip" => {
            // .tt-we: 21px Arial Bold digits with a 7px gap, tiny PM at left:18px bottom:10px.
            let grey = Col::hex(0x8a8a8a);
            let w9 = g.text_width("9", 21.0, 700, "Arial");
            let w17 = g.text_width("17", 21.0, 700, "Arial");
            let total = w9 + 7.0 + w17;
            let x0 = cx - total * 0.5;
            g.text_in(Rect::new(x0, r.y, w9 + 2.0, r.h), "9", 21.0, 700, grey, 0, "Arial");
            g.text_in(Rect::new(x0 + w9 + 7.0, r.y, w17 + 2.0, r.h), "17", 21.0, 700, grey, 0, "Arial");
            g.text_in(Rect::new(r.x + 18.0, r.bottom() - 16.0, 36.0, 6.0), "PM", 6.0, 700, grey, 0, "Arial");
        }
        "classic" => {
            let bright = Col::hex(0xf4f7ff);
            let sub = Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.72);
            g.text_in(Rect::new(cx - 60.0, cy - 13.5, 120.0, 18.0), "10:24", 18.0, 600, bright, 1, UI_FONT);
            g.text_in(Rect::new(cx - 60.0, cy + 7.5, 120.0, 6.0), "WED, 16 DEC", 5.0, 600, sub, 1, UI_FONT);
        }
        "card" => {
            let bright = Col::hex(0xf4f7ff);
            let sub = Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.72);
            let tw = g.text_width("10:24", 18.0, 600, UI_FONT).max(g.text_width("WED, 16 DEC", 5.0, 600, UI_FONT));
            let bw = tw + 20.0;
            let cr = Rect::new(cx - bw * 0.5, cy - 20.5, bw, 41.0);
            g.fill_round(cr, 7.0, Col::new(8.0 / 255.0, 10.0 / 255.0, 17.0 / 255.0, 0.60));
            g.stroke_round(cr.inset(0.5, 0.5), 6.5, Col::white(0.15), 1.0);
            g.text_in(Rect::new(cx - 50.0, cr.y + 7.0, 100.0, 18.0), "10:24", 18.0, 600, bright, 1, UI_FONT);
            g.text_in(Rect::new(cx - 50.0, cr.y + 28.0, 100.0, 6.0), "WED, 16 DEC", 5.0, 600, sub, 1, UI_FONT);
        }
        "tiles" => {
            let bright = Col::hex(0xf4f7ff);
            let sub = Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.72);
            let tile = 22.0;
            let colon_w = 8.0;
            let row_w = tile * 2.0 + colon_w;
            let row_top = cy - 15.3;
            let x0 = cx - row_w * 0.5;
            for (i, txt) in ["10", "24"].iter().enumerate() {
                let tr = Rect::new(x0 + i as f32 * (tile + colon_w), row_top, tile, tile);
                g.fill_round(tr, 5.0, Col::new(8.0 / 255.0, 10.0 / 255.0, 17.0 / 255.0, 0.66));
                g.stroke_round(tr.inset(0.5, 0.5), 4.5, Col::white(0.14), 1.0);
                g.text_in(tr, txt, 11.5, 600, bright, 1, UI_FONT);
            }
            g.text_in(Rect::new(x0 + tile, row_top, colon_w, tile), ":", 11.5, 600, Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.86), 1, UI_FONT);
            g.text_in(Rect::new(cx - 60.0, row_top + 25.0, 120.0, 5.5), "WEDNESDAY, 16 DEC", 4.6, 600, sub, 1, UI_FONT);
        }
        "split" => {
            let bright = Col::hex(0xf4f7ff);
            let sub = Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.72);
            let time_w = g.text_width("10:24", 15.0, 600, UI_FONT);
            let side_w = g.text_width("WED", 5.8, 650, UI_FONT).max(g.text_width("16 Dec", 9.0, 600, UI_FONT));
            let gap = 3.0;
            let total = time_w + gap + 1.0 + gap + side_w;
            let x0 = cx - total * 0.5;
            g.text_in(Rect::new(x0, cy - 7.5, time_w + 2.0, 15.0), "10:24", 15.0, 600, bright, 0, UI_FONT);
            g.fill_round(Rect::new(x0 + time_w + gap, cy - 10.0, 1.0, 20.0), 0.5, Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.5));
            let sx = x0 + time_w + gap + 1.0 + gap;
            let side_top = cy - 9.5;
            g.text_in(Rect::new(sx, side_top, side_w + 2.0, 6.7), "WED", 5.8, 650, sub, 0, UI_FONT);
            g.text_in(Rect::new(sx, side_top + 8.7, side_w + 2.0, 10.4), "16 Dec", 9.0, 600, bright, 0, UI_FONT);
        }
        "poster" => {
            let bright = Col::hex(0xf4f7ff);
            let sub = Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.72);
            let top = cy - 16.75;
            g.text_in(Rect::new(cx - 60.0, top, 120.0, 6.5), "WEDNESDAY", 5.4, 650, sub, 1, UI_FONT);
            g.text_in(Rect::new(cx - 60.0, top + 9.5, 120.0, 15.0), "10:24", 15.0, 600, bright, 1, UI_FONT);
            g.text_in(Rect::new(cx - 60.0, top + 27.5, 120.0, 6.0), "16 DECEMBER", 5.0, 600, sub, 1, UI_FONT);
        }
        "bar" => {
            let bright = Col::hex(0xf4f7ff);
            let sub = Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.72);
            let time_w = g.text_width("10:24", 11.5, 600, UI_FONT);
            let side_w = g.text_width("WED", 5.8, 650, UI_FONT).max(g.text_width("16 Dec", 9.0, 600, UI_FONT));
            let gap = 5.0;
            let bw = 18.0 + time_w + gap + 1.0 + gap + side_w;
            let br = Rect::new(cx - bw * 0.5, cy - 16.0, bw, 32.0);
            g.fill_round(br, 16.0, Col::new(8.0 / 255.0, 10.0 / 255.0, 17.0 / 255.0, 0.60));
            g.stroke_round(br.inset(0.5, 0.5), 15.5, Col::white(0.15), 1.0);
            let content_x = br.x + 9.0;
            g.text_in(Rect::new(content_x, cy - 5.75, time_w + 2.0, 11.5), "10:24", 11.5, 600, bright, 0, UI_FONT);
            let vx = content_x + time_w + gap;
            g.fill_round(Rect::new(vx, cy - 10.0, 1.0, 20.0), 0.5, Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.5));
            let sx = vx + 1.0 + gap;
            let side_top = cy - 9.5;
            g.text_in(Rect::new(sx, side_top, side_w + 2.0, 6.7), "WED", 5.8, 650, sub, 0, UI_FONT);
            g.text_in(Rect::new(sx, side_top + 8.7, side_w + 2.0, 10.4), "16 Dec", 9.0, 600, bright, 0, UI_FONT);
        }
        _ => {
            let bright = Col::hex(0xf4f7ff);
            let sub = Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.72);
            let tw = g.text_width("10:24", 15.0, 600, UI_FONT).max(g.text_width("WED, 16 DEC", 5.0, 600, UI_FONT));
            let bw = tw + 18.0;
            let or = Rect::new(cx - bw * 0.5, cy - 18.0, bw, 36.0);
            g.stroke_round(or.inset(0.5, 0.5), 5.5, Col::new(244.0 / 255.0, 247.0 / 255.0, 1.0, 0.5), 1.0);
            g.text_in(Rect::new(cx - 50.0, or.y + 6.0, 100.0, 15.0), "10:24", 15.0, 600, bright, 1, UI_FONT);
            g.text_in(Rect::new(cx - 50.0, or.y + 24.0, 100.0, 6.0), "WED, 16 DEC", 5.0, 600, sub, 1, UI_FONT);
        }
    }
    if active {
        g.stroke_round(r.inset(-1.2, -1.2), 13.2, Col::new(124.0 / 255.0, 185.0 / 255.0, 1.0, 0.95), 1.8);
        g.stroke_round(r.inset(-6.0, -6.0), 17.0, Col::new(124.0 / 255.0, 185.0 / 255.0, 1.0, 0.12), 4.0);
        g.fill_circle(r.right() - 9.0, r.y + 9.0, 4.6, Col::hex(0x0d1730));
        g.fill_circle(r.right() - 9.0, r.y + 9.0, 3.0, Col::white(0.95));
    } else {
        g.stroke_round(r.inset(0.5, 0.5), 11.5, Col::white(0.14), 1.0);
    }
}

fn profile_summary(s: &UiState, p: &crate::settings::Profile) -> String {
    let mut images = 0;
    let mut colors = 0;
    let mut clocks = Vec::new();
    for m in &s.app.monitors {
        let d = p.displays.get(&m.id);
        if let Some(d) = d {
            if d.backdrop.is_some() { colors += 1; } else if d.wallpaper.is_some() { images += 1; }
            if d.clock_enabled { clocks.push(m.label.clone()); }
        }
    }
    let mut bg_parts = Vec::new();
    if images > 0 { bg_parts.push(format!("{images} image{}", if images == 1 { "" } else { "s" })); }
    if colors > 0 { bg_parts.push(format!("{colors} colour{}", if colors == 1 { "" } else { "s" })); }
    let bg = if bg_parts.is_empty() { "no background".to_string() } else { bg_parts.join(" + ") };
    let clock = if clocks.is_empty() { "clock off".to_string() } else { format!("clock on {}", clocks.join(" and ")) };
    let ck = &p.clock;
    format!(
        "{bg}, {clock}, {}{}, {}, {} {} px",
        if ck.use_24h { "24-hour" } else { "12-hour" },
        if ck.show_seconds { " with seconds" } else { "" },
        template_label(ck.template_id()),
        ck.font_family,
        ck.font_size.round() as i32
    )
}

fn draw_profiles_page(g: &mut Gfx, s: &mut UiState, w_log: f32, h_log: f32, oy: f32) -> f32 {
    let _ = (w_log, h_log);
    let head_bottom = draw_head(
        g, s, oy, "Profiles",
        &["Save a complete look, wallpapers and clock included, then switch whenever the", "mood changes."],
        None, MUTED,
    );
    // Save current setup button, bottom-aligned with the heading block.
    let save_label = "Save current setup";
    let tw = g.text_width(save_label, 12.5, 650, UI_FONT);
    let bw = 14.0 + 14.0 + 7.0 + tw + 14.0;
    let by = PAGE_TOP + oy + 30.8 + 7.0 + 37.5 - 2.0 - 34.0;
    s.button(g, Rect::new(CONTENT_X + s.page_w - bw, by, bw, 34.0), save_label, BtnStyle::Primary, true, Act::SaveProfile);

    let grid_top = head_bottom;
    let gap = 16.0;
    let cw = (s.page_w - gap) * 0.5;
    let preview_h = 134.0;
    let card_h = 270.0;
    let profiles = s.app.settings.profiles.clone();
    let active_id = s.app.settings.active_profile.clone();
    for (idx, p) in profiles.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let card = Rect::new(CONTENT_X + col as f32 * (cw + gap), grid_top + row as f32 * (card_h + gap), cw, card_h);
        let active = active_id.as_deref() == Some(p.id.as_str());
        s.panel(g, card, 18.0);
        if active {
            g.stroke_round(card.inset(0.5, 0.5), 17.5, Col::new(124.0 / 255.0, 185.0 / 255.0, 1.0, 0.55), 1.4);
        }
        s.hit_clip = Rect::new(card.x, card.y, card.w, card.h);
        // Preview strip: 84px outer bezel with a 3px frame and 78px screen,
        // matching the .mini-display / .mini-display-screen CSS.
        let mut dims: Vec<(f32, f32)> = Vec::new();
        let max_outer = (card.w - 36.0) * 0.46;
        for m in &s.app.monitors {
            let outer_w = (84.0 * m.width as f32 / m.height.max(1) as f32).min(max_outer);
            dims.push((outer_w, (outer_w - 6.0).max(16.0)));
        }
        let total_outer: f32 = dims.iter().map(|d| d.0).sum::<f32>() + 10.0 * (dims.len().saturating_sub(1)) as f32;
        let mut ox = card.x + (card.w - total_outer) * 0.5;
        let outer_y = card.y + (preview_h - 84.0) * 0.5;
        for (mi, m) in s.app.monitors.iter().enumerate() {
            let (outer_w, mw) = dims[mi];
            let mh = 78.0f32;
            let outer = Rect::new(ox, outer_y, outer_w, 84.0);
            let mr = Rect::new(ox + 3.0, outer_y + 3.0, mw, mh);
            // Monitor bezel.
            g.fill_gradient_angle(outer, 8.0, Col::hex(0x3a4259), Col::hex(0x111521), 155.0);
            g.fill_round(Rect::new(outer.x + 4.0, outer.y + 0.8, outer.w - 8.0, 1.0), 0.5, Col::white(0.18));
            let d = p.displays.get(&m.id).cloned().unwrap_or_default();
            let bg = d.backdrop.clone();
            let wp = if bg.is_some() { None } else { d.wallpaper.clone().filter(|p| !p.trim().is_empty()) };
            if let Some(b) = &bg {
                fill_backdrop(g, mr, 5.0, b);
            } else {
                // Default .mini-display-screen gradient is always visible behind
                // an empty screen (including when only the clock is enabled).
                g.fill_gradient_angle(mr, 5.0, Col::hex(0x243556), Col::hex(0x2c2448), 140.0);
                if let Some(path) = &wp {
                    if let Some(bmp) = s.images.get(g, path, mw.round() as u32, mh.round() as u32, 5.0) {
                        draw_bitmap(g, &bmp, mr, 1.0);
                    }
                } else if !d.clock_enabled {
                    g.text_c(mr.x + mr.w * 0.5, mr.y + mr.h * 0.5, "No wallpaper", 9.5, 500, Col::white(0.55), UI_FONT);
                }
            }
            if d.clock_enabled {
                g.push_clip(mr);
                clock_live_visual(g, mr, m, &p.clock);
                g.pop_clip();
            }
            ox += outer_w + 10.0;
        }
        // Divider between preview and body.
        g.fill_rect(Rect::new(card.x + 1.0, card.y + preview_h, card.w - 2.0, 1.0), Col::white(0.075));
        // Body.
        let bx = card.x + 19.0;
        let name_cy = card.y + preview_h + 16.0 + 11.0;
        g.text(bx, name_cy, &p.name, 16.0, 600, TEXT, UI_FONT);
        if active {
            let acw = g.text_width("Active", 10.0, 600, UI_FONT) + 14.0;
            let ar = Rect::new(card.right() - 19.0 - acw, name_cy - 9.5, acw, 19.0);
            g.fill_round(ar, 9.5, Col::new(120.0 / 255.0, 183.0 / 255.0, 1.0, 0.14));
            g.stroke_round(ar.inset(0.5, 0.5), 9.0, Col::new(120.0 / 255.0, 183.0 / 255.0, 1.0, 0.25), 1.0);
            g.text_c(ar.x + ar.w * 0.5, name_cy, "Active", 10.0, 600, Col::hex(0xcfe6ff), UI_FONT);
        }
        let meta = profile_summary(s, p);
        let meta_line = ellipsize(g, &meta, 11.5, 450, card.w - 38.0);
        g.text(bx, name_cy + 11.0 + 6.0 + 8.6, &meta_line, 11.5, 450, MUTED, UI_FONT);
        let actions_y = name_cy + 11.0 + 6.0 + 17.25 + 14.0;
        let apply_w = g.text_width("Apply", 11.5, 650, UI_FONT) + 24.0;
        let upd_w = g.text_width("Update", 11.5, 550, UI_FONT) + 20.0;
        s.button(g, Rect::new(bx, actions_y, apply_w, 29.0), "Apply", BtnStyle::Primary, true, Act::ProfileApply(p.id.clone()));
        s.button(g, Rect::new(bx + apply_w + 7.0, actions_y, upd_w, 29.0), "Update", BtnStyle::Normal, true, Act::ProfileUpdate(p.id.clone()));
        // Icon-only ghost buttons on the right.
        let del_r = Rect::new(card.right() - 19.0 - 29.0, actions_y, 29.0, 29.0);
        let ren_r = Rect::new(del_r.x - 6.0 - 29.0, actions_y, 29.0, 29.0);
        let hov_ren = s.hover(ren_r);
        if hov_ren { g.fill_round(ren_r, 8.0, Col::white(0.06)); }
        draw_icon(g, Icon::Pencil, Rect::new(ren_r.x + 8.0, ren_r.y + 8.0, 13.0, 13.0), if hov_ren { TEXT } else { TEXT2 }, 1.6);
        s.hit(ren_r, Act::ProfileRename(p.id.clone()));
        let hov_del = s.hover(del_r);
        if hov_del {
            g.fill_round(del_r, 8.0, Col::new(1.0, 122.0 / 255.0, 122.0 / 255.0, 0.14));
            g.stroke_round(del_r.inset(0.5, 0.5), 7.5, Col::new(1.0, 122.0 / 255.0, 122.0 / 255.0, 0.35), 1.0);
        }
        draw_icon(g, Icon::Trash, Rect::new(del_r.x + 8.0, del_r.y + 8.0, 13.0, 13.0), if hov_del { Col::hex(0xffb3b3) } else { TEXT2 }, 1.6);
        s.hit(del_r, Act::ProfileDelete(p.id.clone()));
    }
    // "Save another look" tile.
    let add_idx = profiles.len();
    let add_col = add_idx % 2;
    let add_row = add_idx / 2;
    let add_h = 232.0;
    let add = Rect::new(CONTENT_X + add_col as f32 * (cw + gap), grid_top + add_row as f32 * (card_h + gap), cw, add_h);
    let ahov = s.hover(add);
    g.fill_round(add, 18.0, Col::white(if ahov { 0.035 } else { 0.018 }));
    g.stroke_round(add.inset(0.6, 0.6), 17.5, Col::white(if ahov { 0.26 } else { 0.14 }), 1.2);
    let icx = add.x + add.w * 0.5;
    let icy = add.y + 78.0;
    g.fill_circle(icx, icy, 18.0, Col::white(0.055));
    g.stroke_circle(icx, icy, 17.5, Col::white(0.14), 1.2);
    draw_icon(g, Icon::Plus, Rect::new(icx - 7.0, icy - 7.0, 14.0, 14.0), TEXT, 1.8);
    g.text_c(icx, add.y + 122.0, "Save another look", 13.5, 600, TEXT, UI_FONT);
    g.text_c(icx, add.y + 148.0, "Capture the current wallpapers and", 11.5, 450, MUTED, UI_FONT);
    g.text_c(icx, add.y + 165.0, "clock style as a new profile.", 11.5, 450, MUTED, UI_FONT);
    let _ = s.hit(add, Act::SaveProfile);
    s.hit_clip = Rect::new(SIDEBAR_W, 0.0, w_log - SIDEBAR_W, h_log);
    add.bottom() + 26.0
}

fn draw_general_page(g: &mut Gfx, s: &mut UiState, w_log: f32, h_log: f32, oy: f32) -> f32 {
    let _ = (w_log, h_log);
    let head_bottom = draw_head(
        g, s, oy, "General",
        &["Startup, migration from Wallpaper Engine, and where your setup lives."],
        None, MUTED,
    );
    let x = CONTENT_X;
    let w = s.page_w;
    let mut y = head_bottom;
    // Card helper.
    let setting_icon = |g: &mut Gfx, r: Rect, icon: Icon| {
        g.fill_round(r, 10.0, Col::white(0.055));
        g.stroke_round(r.inset(0.5, 0.5), 9.5, Col::white(0.08), 1.0);
        draw_icon(g, icon, r.inset(9.0, 9.0), TEXT2, 1.6);
    };

    // 1. Launch at startup.
    let c1 = Rect::new(x, y, w, 96.0);
    s.panel(g, c1, 18.0);
    s.hit_clip = Rect::new(c1.x, c1.y, c1.w, c1.h);
    setting_icon(g, Rect::new(c1.x + 19.0, c1.y + 30.0, 36.0, 36.0), Icon::Power);
    let tx = c1.x + 19.0 + 36.0 + 16.0;
    g.text(tx, c1.y + 16.0 + 11.0, "Launch at startup", 13.5, 600, TEXT, UI_FONT);
    let desc1 = "Start Glasspaper quietly in the system tray when you sign in to Windows. No window";
    let desc2 = "opens, the wallpaper and clock simply appear.";
    g.text(tx, c1.y + 16.0 + 22.0 + 6.0 + 8.6, desc1, 11.5, 450, MUTED, UI_FONT);
    g.text(tx, c1.y + 16.0 + 22.0 + 6.0 + 17.25 + 8.6, desc2, 11.5, 450, MUTED, UI_FONT);
    let sw1 = Rect::new(c1.right() - 19.0 - 38.0, c1.y + 48.0 - 11.0, 38.0, 22.0);
    s.switch(g, sw1, s.app.launch_enabled, Act::ToggleStartup);
    y = c1.bottom() + 15.0;

    // Interface language (follows Windows by default; Thai or English can be forced).
    let c_lang = Rect::new(x, y, w, 84.0);
    s.panel(g, c_lang, 18.0);
    s.hit_clip = Rect::new(c_lang.x, c_lang.y, c_lang.w, c_lang.h);
    setting_icon(g, Rect::new(c_lang.x + 19.0, c_lang.y + 24.0, 36.0, 36.0), Icon::Sliders);
    g.text(tx, c_lang.y + 14.0 + 10.0, "Interface language", 13.5, 600, TEXT, UI_FONT);
    g.text(tx, c_lang.y + 14.0 + 20.0 + 6.0 + 8.0, "Follows Windows and applies to this window immediately.", 11.5, 450, MUTED, UI_FONT);
    let lang_setting = crate::settings::normalize_language_setting(&s.app.settings.language);
    let lang_labels = ["Auto", "English", "ไทย"];
    let lang_codes = ["auto", "en", "th"];
    let lang_active = lang_codes.iter().position(|c| *c == lang_setting).unwrap_or(0);
    let lang_total = {
        let mut tw = 8.0;
        for l in lang_labels { tw += g.text_width(l, 12.0, 550, UI_FONT) + 24.0 + 2.0; }
        tw - 2.0
    };
    s.segmented(g, c_lang.right() - 19.0 - lang_total, c_lang.y + (84.0 - 36.0) * 0.5, &lang_labels, lang_active, 12.0, |i| Act::SetUiLanguage(lang_codes[i].to_string()));
    y = c_lang.bottom() + 15.0;

    // 2. Hide clocks while a fullscreen app covers a display.
    let c_full = Rect::new(x, y, w, 96.0);
    s.panel(g, c_full, 18.0);
    s.hit_clip = Rect::new(c_full.x, c_full.y, c_full.w, c_full.h);
    setting_icon(g, Rect::new(c_full.x + 19.0, c_full.y + 30.0, 36.0, 36.0), Icon::Clock);
    g.text(tx, c_full.y + 16.0 + 11.0, "Hide the clock in fullscreen apps", 13.5, 600, TEXT, UI_FONT);
    g.text(tx, c_full.y + 16.0 + 22.0 + 6.0 + 8.6, "When a game, video or presentation covers a display, its desktop clock steps out of", 11.5, 450, MUTED, UI_FONT);
    g.text(tx, c_full.y + 16.0 + 22.0 + 6.0 + 17.25 + 8.6, "the way until you leave fullscreen.", 11.5, 450, MUTED, UI_FONT);
    let sw_full = Rect::new(c_full.right() - 19.0 - 38.0, c_full.y + 48.0 - 11.0, 38.0, 22.0);
    s.switch(g, sw_full, s.app.settings.hide_clock_fullscreen, Act::ToggleHideFullscreen);
    y = c_full.bottom() + 15.0;

    // 3. Import from Wallpaper Engine.
    let c2 = Rect::new(x, y, w, 96.0);
    s.panel(g, c2, 18.0);
    s.hit_clip = Rect::new(c2.x, c2.y, c2.w, c2.h);
    setting_icon(g, Rect::new(c2.x + 19.0, c2.y + 30.0, 36.0, 36.0), Icon::Clock);
    g.text(tx, c2.y + 16.0 + 11.0, "Import from Wallpaper Engine", 13.5, 600, TEXT, UI_FONT);
    g.text(tx, c2.y + 16.0 + 28.0 + 8.6, "Reads Wallpaper Engine's config without changing it. Local image wallpapers come", 11.5, 450, MUTED, UI_FONT);
    g.text(tx, c2.y + 16.0 + 28.0 + 17.25 + 8.6, "across; displays using HTML web wallpapers get the native Glasspaper clock.", 11.5, 450, MUTED, UI_FONT);
    let imp_w = g.text_width("Import setup", 11.5, 550, UI_FONT) + 20.0;
    s.button(g, Rect::new(c2.right() - 19.0 - imp_w, c2.y + 48.0 - 14.5, imp_w, 29.0), "Import setup", BtnStyle::Normal, true, Act::ImportWe);
    y = c2.bottom() + 15.0;

    // 3. Your setup.
    let c3 = Rect::new(x, y, w, 146.0);
    s.panel(g, c3, 18.0);
    s.hit_clip = Rect::new(c3.x, c3.y, c3.w, c3.h);
    setting_icon(g, Rect::new(c3.x + 19.0, c3.y + 30.0, 36.0, 36.0), Icon::Folder);
    g.text(tx, c3.y + 16.0 + 11.0, "Your setup", 13.5, 600, TEXT, UI_FONT);
    g.text(tx, c3.y + 16.0 + 28.0 + 8.6, "Settings are saved automatically as JSON. Wallpaper Engine, Steam and your", 11.5, 450, MUTED, UI_FONT);
    g.text(tx, c3.y + 16.0 + 28.0 + 17.25 + 8.6, "pictures are never modified.", 11.5, 450, MUTED, UI_FONT);
    let of_w = g.text_width("Open folder", 11.5, 550, UI_FONT) + 20.0;
    s.button(g, Rect::new(c3.right() - 19.0 - of_w, c3.y + 48.0 - 14.5, of_w, 29.0), "Open folder", BtnStyle::Normal, true, Act::OpenFolder);
    let path_r = Rect::new(c3.x + 19.0, c3.y + 92.0, c3.w - 38.0, 34.0);
    g.fill_round(path_r, 9.0, Col::new(0.0, 0.0, 0.0, 0.28));
    g.stroke_round(path_r.inset(0.5, 0.5), 8.5, Col::white(0.06), 1.0);
    g.text_in(path_r.inset(11.0, 0.0), &s.app.settings_path, 11.5, 500, TEXT2, 0, UI_FONT);
    y = c3.bottom() + 15.0;

    // 4. Backup and restore.
    let c_backup = Rect::new(x, y, w, 96.0);
    s.panel(g, c_backup, 18.0);
    s.hit_clip = Rect::new(c_backup.x, c_backup.y, c_backup.w, c_backup.h);
    setting_icon(g, Rect::new(c_backup.x + 19.0, c_backup.y + 30.0, 36.0, 36.0), Icon::Import);
    g.text(tx, c_backup.y + 16.0 + 11.0, "Backup and restore", 13.5, 600, TEXT, UI_FONT);
    g.text(tx, c_backup.y + 16.0 + 22.0 + 6.0 + 8.6, "Export your wallpapers, clock style and profiles as one JSON file, then import it on", 11.5, 450, MUTED, UI_FONT);
    g.text(tx, c_backup.y + 16.0 + 22.0 + 6.0 + 17.25 + 8.6, "this or another PC. Original wallpapers and the startup entry stay machine-local.", 11.5, 450, MUTED, UI_FONT);
    let imp_setup_w = g.text_width("Import backup", 11.5, 550, UI_FONT) + 20.0;
    let exp_setup_w = g.text_width("Export backup", 11.5, 550, UI_FONT) + 20.0;
    let imp_setup_r = Rect::new(c_backup.right() - 19.0 - imp_setup_w, c_backup.y + 48.0 - 14.5, imp_setup_w, 29.0);
    s.button(g, imp_setup_r, "Import backup", BtnStyle::Normal, true, Act::ImportSetup);
    s.button(g, Rect::new(imp_setup_r.x - 7.0 - exp_setup_w, c_backup.y + 48.0 - 14.5, exp_setup_w, 29.0), "Export backup", BtnStyle::Normal, true, Act::ExportSetup);
    y = c_backup.bottom() + 15.0;

    // 5. About Glasspaper.
    let c4 = Rect::new(x, y, w, 256.0);
    s.panel(g, c4, 18.0);
    s.hit_clip = Rect::new(c4.x, c4.y, c4.w, c4.h);
    let about_icon = Rect::new(c4.x + 19.0, c4.y + 22.0, 36.0, 36.0);
    g.fill_gradient_angle(about_icon, 11.0, Col::hex(0x83bcff), Col::hex(0x6d63f2), 145.0);
    g.stroke_circle(about_icon.x + 18.0, about_icon.y + 18.0, 10.0, Col::new(1.0, 1.0, 1.0, 0.95), 1.8);
    g.line(about_icon.x + 18.0, about_icon.y + 11.6, about_icon.x + 18.0, about_icon.y + 18.0, Col::white(1.0), 1.8);
    g.line(about_icon.x + 18.0, about_icon.y + 18.0, about_icon.x + 22.0, about_icon.y + 20.4, Col::white(1.0), 1.8);
    let atx = about_icon.right() + 14.0;
    let ver = format!("v{}", env!("CARGO_PKG_VERSION"));
    let vw = g.text_width(&ver, 10.0, 600, UI_FONT) + 14.0;
    g.text(atx, c4.y + 25.0 + 10.0, "Glasspaper", 15.0, 600, TEXT, UI_FONT);
    let name_w = g.text_width("Glasspaper", 15.0, 600, UI_FONT);
    let vr = Rect::new(atx + name_w + 8.0, c4.y + 25.0 + 10.0 - 9.5, vw, 19.0);
    g.fill_round(vr, 9.5, Col::white(0.08));
    g.stroke_round(vr.inset(0.5, 0.5), 9.0, Col::white(0.08), 1.0);
    g.text_c(vr.x + vr.w * 0.5, c4.y + 25.0 + 10.0, &ver, 10.0, 600, TEXT2, UI_FONT);
    g.text(atx, c4.y + 48.0 + 9.0, "A lightweight Windows desktop layer. Static wallpapers through the Windows", 11.5, 450, MUTED, UI_FONT);
    g.text(atx, c4.y + 48.0 + 17.25 + 9.0, "wallpaper service, clock drawn with Direct2D and DirectWrite. No browser engine", 11.5, 450, MUTED, UI_FONT);
    g.text(atx, c4.y + 48.0 + 34.5 + 9.0, "behind your wallpaper or clock.", 11.5, 450, MUTED, UI_FONT);
    // Info grid 3 x 2.
    let active_name = s.app.settings.profiles.iter().find(|p| Some(p.id.as_str()) == s.app.settings.active_profile.as_deref()).map(|p| p.name.clone()).unwrap_or_else(|| "Not saved".into());
    let repaint = if s.app.settings.clock.show_seconds { "Once per second" } else { "Once per minute" };
    let fonts_str = format!("{} families", s.app.fonts.len());
    let grid_top = c4.y + 122.0;
    let gx = c4.x + 19.0;
    let gw = c4.w - 38.0;
    let gap = 10.0;
    let iw = (gw - gap * 2.0) / 3.0;
    let info: [(&str, String); 6] = [
        ("Close button", "Hides to system tray".into()),
        ("Clock rendering", "Direct2D + DirectWrite".into()),
        ("Wallpaper API", "IDesktopWallpaper".into()),
        ("Clock repaint", repaint.into()),
        ("Active profile", active_name.clone()),
        ("Installed fonts", fonts_str),
    ];
    for (i, (label, value)) in info.iter().enumerate() {
        let col = i % 3;
        let row = i / 3;
        let r = Rect::new(gx + col as f32 * (iw + gap), grid_top + row as f32 * 56.0, iw, 46.0);
        g.fill_round(r, 10.0, Col::white(0.035));
        g.stroke_round(r.inset(0.5, 0.5), 9.5, Col::white(0.06), 1.0);
        g.text(r.x + 13.0, r.y + 13.0 + 7.0, label, 10.5, 500, MUTED, UI_FONT);
        let vline = ellipsize(g, value, 12.0, 600, r.w - 26.0);
        g.text(r.x + 13.0, r.y + 28.0 + 8.0, &vline, 12.0, 600, TEXT, UI_FONT);
    }
    s.hit_clip = Rect::new(SIDEBAR_W, 0.0, w_log - SIDEBAR_W, h_log);
    c4.bottom() + 26.0
}
