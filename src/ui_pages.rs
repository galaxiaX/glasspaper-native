// Included from ui.rs: page and chrome rendering.

fn foreground_clock_state(s: &UiState) -> (bool, Vec<String>) {
    let live: Vec<String> = s
        .app
        .monitors
        .iter()
        .filter(|m| s.app.display(&m.id).clock_enabled)
        .map(|m| m.label.clone())
        .collect();
    (!live.is_empty(), live)
}

fn draw_sidebar(g: &mut Gfx, s: &mut UiState, w_log: f32, h_log: f32) {
    let _ = w_log;
    // Traffic lights.
    let lights = [((27.0, 26.0), Col::hex(0xff5f57), Act::WinClose), ((47.0, 26.0), Col::hex(0xfebc2e), Act::WinMin), ((67.0, 26.0), Col::hex(0x28c840), Act::WinMax)];
    let group_hover = Rect::new(14.0, 16.0, 64.0, 20.0).contains(s.mouse.0, s.mouse.1) && s.modal.is_none();
    for (i, ((cx, cy), col, act)) in lights.iter().enumerate() {
        let (cx, cy) = (*cx, *cy);
        g.fill_circle(cx, cy, 6.0, *col);
        g.stroke_circle(cx, cy, 6.0, Col::black(0.26), 0.8);
        if group_hover {
            let dc = Col::black(0.66);
            match i {
                0 => {
                    g.line(cx - 2.5, cy - 2.5, cx + 2.5, cy + 2.5, dc, 1.4);
                    g.line(cx + 2.5, cy - 2.5, cx - 2.5, cy + 2.5, dc, 1.4);
                }
                1 => {
                    g.line(cx - 3.0, cy, cx + 3.0, cy, dc, 1.4);
                }
                _ => {
                    g.line(cx - 2.8, cy - 2.8, cx + 2.8, cy - 2.8, dc, 1.2);
                    g.line(cx - 2.8, cy - 2.8, cx - 2.8, cy + 2.8, dc, 1.2);
                    g.line(cx - 2.8, cy + 2.8, cx + 2.8, cy + 2.8, dc, 1.2);
                    g.line(cx + 2.8, cy - 1.0, cx + 2.8, cy + 2.8, dc, 1.2);
                }
            }
        }
        s.hit(Rect::new(cx - 9.0, cy - 9.0, 18.0, 18.0), act.clone());
    }

    // Brand.
    g.fill_round(Rect::new(24.0, 60.0, 36.0, 36.0), 12.0, Col::new(79.0 / 255.0, 108.0 / 255.0, 1.0, 0.20));
    g.fill_gradient_angle(Rect::new(22.0, 56.0, 36.0, 36.0), 11.0, Col::hex(0x83bcff), Col::hex(0x6d63f2), 145.0);
    g.stroke_round(Rect::new(22.5, 56.5, 35.0, 35.0), 10.5, Col::white(0.12), 1.0);
    g.stroke_circle(40.0, 74.0, 10.0, Col::new(1.0, 1.0, 1.0, 0.94), 1.7);
    g.line(40.0, 67.6, 40.0, 74.0, Col::white(1.0), 1.7);
    g.line(40.0, 74.0, 44.0, 76.4, Col::white(1.0), 1.7);
    g.fill_circle(40.0, 74.0, 1.6, AMBER);
    let tag = "Glasspaper";
    g.text(69.0, 66.5, tag, 15.5, 650, TEXT, UI_FONT);
    g.text(69.0, 83.5, "Wallpapers, quietly.", 10.5, 450, MUTED, UI_FONT);

    // Nav items.
    let any_clock = foreground_clock_state(s).0;
    let items: [(Page, &str, Icon, Option<usize>, bool); 4] = [
        (Page::Displays, "Displays", Icon::Displays, Some(s.app.monitors.len()), false),
        (Page::Clock, "Clock", Icon::Clock, None, any_clock),
        (Page::Profiles, "Profiles", Icon::Profiles, Some(s.app.settings.profiles.len()), false),
        (Page::General, "General", Icon::Sliders, None, false),
    ];
    let mut top = 113.0f32;
    for (page, label, icon, badge, live) in items {
        let r = Rect::new(14.0, top, 194.0, 40.0);
        let active = s.page == page;
        let hov = s.hover(r) && s.modal.is_none();
        if active {
            g.fill_round_vgrad(r, 11.0, Col::white(0.135), Col::white(0.075));
            g.stroke_round(r.inset(0.5, 0.5), 10.5, Col::white(0.11), 1.0);
            g.fill_round(Rect::new(r.x + 12.0, r.y + 1.0, r.w - 24.0, 1.0), 0.5, Col::white(0.10));
        } else if hov {
            g.fill_round(r, 11.0, Col::white(0.045));
        }
        let cy = top + 20.0;
        let ic = if active { ACCENT } else { Col::new(TEXT2.r, TEXT2.g, TEXT2.b, 0.80) };
        draw_icon(g, icon, Rect::new(26.0, cy - 8.5, 17.0, 17.0), ic, 1.65);
        let tc = if active { Col::white(1.0) } else { TEXT2 };
        g.text(55.0, cy, label, 13.5, 500, tc, UI_FONT);
        if live {
            g.fill_circle(188.5, cy, 6.5, Col::new(126.0 / 255.0, 226.0 / 255.0, 207.0 / 255.0, 0.13));
            g.fill_circle(188.5, cy, 3.0, MINT);
        } else if let Some(n) = badge {
            if n > 0 {
                let ns = n.to_string();
                let tw = g.text_width(&ns, 10.5, 600, UI_FONT);
                let br = Rect::new(196.5 - (tw + 14.0), cy - 9.0, tw + 14.0, 18.0);
                g.fill_round(br, 9.0, Col::white(if active { 0.10 } else { 0.065 }));
                g.text_c(br.x + br.w * 0.5, cy, &ns, 10.5, 600, if active { TEXT2 } else { MUTED }, UI_FONT);
            }
        }
        s.hit(r, Act::Nav(page));
        top += 44.0;
    }

    // Sidebar footer card.
    let (live_any, labels) = foreground_clock_state(s);
    let status = if live_any { "Clock is live" } else { "Clock is off" };
    let sub_text = if live_any {
        format!("Drawn natively on {}.", if labels.len() > 1 { format!("{} and {}", labels[..labels.len() - 1].join(", "), labels[labels.len() - 1]) } else { labels.join("") })
    } else {
        "Turn on the clock for a display in Displays.".to_string()
    };
    let sub_lines = s.wrap_lines(g, &sub_text, 11.0, 450, 166.0);
    let active_profile = s.app.settings.profiles.iter().find(|p| Some(p.id.as_str()) == s.app.settings.active_profile.as_deref()).map(|p| p.name.clone()).unwrap_or_else(|| "Not saved".into());
    let refresh = if s.app.settings.clock.show_seconds { "Every second" } else { "Every minute" };
    let card_h = 13.0 + 18.5 + 7.0 + sub_lines.len() as f32 * 16.5 + 19.0 + 16.5 + 4.0 + 16.5 + 12.0;
    let tip_top = h_log - 15.0 - 30.5;
    let card_bottom = tip_top - 9.0;
    let card_top = card_bottom - card_h;
    let card = Rect::new(14.0, card_top, 194.0, card_h);
    g.fill_round_vgrad(card, 16.0, Col::new(6.0 / 255.0, 9.0 / 255.0, 17.0 / 255.0, 0.46), Col::new(6.0 / 255.0, 9.0 / 255.0, 17.0 / 255.0, 0.28));
    g.stroke_round(card.inset(0.5, 0.5), 15.5, Col::white(0.075), 1.0);
    g.fill_round(Rect::new(card.x + 14.0, card.y + 1.0, card.w - 28.0, 1.0), 0.5, Col::white(0.05));
    let cy = card_top + 13.0 + 9.0;
    let dot_col = if live_any { MINT } else { Col::hex(0x77819a) };
    g.fill_circle(27.0 + 3.5, cy, 7.0, dot_col.with_a(if live_any { 0.11 } else { 0.10 }));
    g.fill_circle(27.0 + 3.5, cy, 3.3, dot_col);
    g.text(42.0, cy, status, 12.5, 600, TEXT, UI_FONT);
    let mut y = card_top + 13.0 + 18.5 + 7.0;
    for line in &sub_lines {
        g.text(27.0, y + 8.25, line, 11.0, 450, MUTED, UI_FONT);
        y += 16.5;
    }
    y += 9.0;
    g.fill_rect(Rect::new(27.0, y, 168.0, 1.0), Col::white(0.065));
    y += 10.0;
    g.text(27.0, y + 8.25, "Profile", 11.0, 450, MUTED, UI_FONT);
    g.text_w(194.0 - 13.0, y + 8.25, &active_profile, 11.0, 550, TEXT2, UI_FONT);
    y += 16.5 + 4.0;
    g.text(27.0, y + 8.25, "Refresh", 11.0, 450, MUTED, UI_FONT);
    g.text_w(194.0 - 13.0, y + 8.25, refresh, 11.0, 550, TEXT2, UI_FONT);

    let tip = ["Closing this window keeps", "Glasspaper in the system tray."];
    for (i, line) in tip.iter().enumerate() {
        g.text_c(SIDEBAR_W * 0.5, tip_top + 8.0 + i as f32 * 15.2, line, 10.5, 450, Col::hex(0x6b7590), UI_FONT);
    }
}

fn draw_page(g: &mut Gfx, s: &mut UiState, page: Page, w_log: f32, h_log: f32) -> f32 {
    let oy = -s.scroll;
    match page {
        Page::Displays => draw_displays_page(g, s, w_log, h_log, oy),
        Page::Clock => draw_clock_page(g, s, w_log, h_log, oy),
        Page::Profiles => draw_profiles_page(g, s, w_log, h_log, oy),
        Page::General => draw_general_page(g, s, w_log, h_log, oy),
    }
}

fn draw_head(g: &mut Gfx, s: &mut UiState, oy: f32, title: &str, sub_lines: &[&str], pill_text: Option<&str>, dot: Col) -> f32 {
    let x = CONTENT_X + 2.0;
    g.text(x, PAGE_TOP + oy + 16.0, title, 28.0, 650, TEXT, UI_FONT);
    let sub_top = PAGE_TOP + oy + 30.8 + 7.0;
    for (i, line) in sub_lines.iter().enumerate() {
        g.text(x, sub_top + i as f32 * 18.75 + 9.4, line, 12.5, 450, TEXT2, UI_FONT);
    }
    let total_h = 30.8 + 7.0 + sub_lines.len() as f32 * 18.75;
    if let Some(p) = pill_text {
        let right = CONTENT_X + s.page_w - 2.0;
        let cy = PAGE_TOP + oy + total_h - 12.0;
        s.pill(g, right, cy, p, dot);
    }
    PAGE_TOP + oy + total_h + 18.0
}

fn backdrop_label(b: &Backdrop) -> String {
    if b.kind == "solid" {
        return format!("Solid colour {}", b.colors.first().cloned().unwrap_or_default());
    }
    let from = b.colors.first().cloned().unwrap_or_default().to_uppercase();
    let to = b.colors.get(1).cloned().unwrap_or_default().to_uppercase();
    let angle = b.angle.round() as i32;
    let preset = GRADIENT_PRESETS.iter().find(|p| p.1.eq_ignore_ascii_case(&from) && p.2.eq_ignore_ascii_case(&to) && p.3.round() as i32 == angle);
    let name = preset.map(|p| format!("{} gradient", p.0)).unwrap_or_else(|| "Gradient".into());
    format!("{name} · {from} → {to} · {angle}°")
}

fn fill_backdrop(g: &Gfx, r: Rect, radius: f32, b: &Backdrop) {
    let c0 = Col::parse(b.colors.first().map(|x| x.as_str()).unwrap_or("#1E293B")).unwrap_or(Col::hex(0x1E293B));
    if b.kind == "solid" {
        g.fill_round(r, radius, c0);
    } else {
        let c1 = Col::parse(b.colors.get(1).map(|x| x.as_str()).unwrap_or("#2C5364")).unwrap_or(c0);
        g.fill_gradient_angle(r, radius, c0, c1, b.angle);
    }
}

/// Frame time helper used by every clock preview.
fn current_parts(c: &ClockSettings) -> (String, String, String, String) {
    let now = Local::now();
    let h24 = now.hour();
    let h12 = match h24 % 12 { 0 => 12, x => x };
    let hour = if c.use_24h { format!("{h24:02}") } else if c.leading_zero { format!("{h12:02}") } else { format!("{h12}") };
    let minute = format!("{:02}", now.minute());
    let second = format!("{:02}", now.second());
    let ampm = if !c.use_24h && c.show_ampm { if h24 < 12 { "AM" } else { "PM" } } else { "" };
    (hour, minute, second, ampm.to_string())
}

fn draw_mini_clock(g: &mut Gfx, s: &mut UiState, screen: Rect, m: &crate::monitors::MonitorInfo, d: &DisplaySettings) {
    if !d.clock_enabled {
        return;
    }
    let c = s.app.settings.clock.clone();
    // Mini previews use the same template and font-size formula as the live
    // preview, just inside a smaller screen-sized coordinate box.
    g.push_clip(screen);
    clock_live_visual(g, screen, m, &c);
    g.pop_clip();
}

fn draw_displays_page(g: &mut Gfx, s: &mut UiState, w_log: f32, h_log: f32, oy: f32) -> f32 {
    let _ = (w_log, h_log);
    let count = s.app.monitors.len();
    let pill = format!("{count} display{} connected", if count == 1 { "" } else { "s" });
    let head_bottom = draw_head(
        g,
        s,
        oy,
        "Displays",
        &["Give each screen its own view. Use a photo, a solid colour or a gradient, drop on", "image straight onto a display, and decide where the clock lives."],
        Some(pill.as_str()),
        if count > 0 { MINT } else { MUTED },
    );

    // ----- Arrangement panel -----
    let panel = Rect::new(CONTENT_X, head_bottom, s.page_w, 352.0);
    s.panel(g, panel, 18.0);
    let px = panel.x + 18.0;
    g.text(px, panel.y + 15.0 + 8.0, "Arrangement", 11.0, 600, MUTED, UI_FONT);
    g.text(px, panel.y + 15.0 + 16.5 + 2.0 + 11.0, "Your desktop at a glance", 15.0, 600, TEXT, UI_FONT);
    // Reset layout button (disabled when no custom preview layout).
    let has_layout = !s.app.settings.layout.is_empty();
    let reset_w = g.text_width("Reset layout", 11.5, 550, UI_FONT) + 20.0;
    let reset_r = Rect::new(panel.right() - 18.0 - reset_w, panel.y + 15.0, reset_w, 29.0);
    let _ = s.button(g, reset_r, "Reset layout", BtnStyle::Ghost, has_layout, Act::ResetLayout);
    // Stage hint, right aligned before the reset button.
    let hint_lines = ["Drag to rearrange this preview. Windows display settings stay", "untouched."];
    let hint_right = reset_r.x - 10.0;
    for (i, l) in hint_lines.iter().enumerate() {
        g.text_w(hint_right, panel.y + 15.0 + 8.0 + i as f32 * 15.95, l, 11.0, 450, MUTED, UI_FONT);
    }

    // Stage.
    let stage = Rect::new(px, panel.y + 15.0 + 41.0 + 12.0, panel.w - 36.0, 264.0);
    s.stage_rect = stage;
    if let Some(b) = &s.stage_bmp {
        draw_bitmap(g, b, stage, 1.0);
    }
    g.stroke_round(stage.inset(0.5, 0.5), 15.0, Col::white(0.065), 1.0);

    s.hit_clip = Rect::new(panel.x, panel.y, panel.w, panel.h);
    // While a tile is being dragged its live pixel position is drawn directly,
    // just like the original DOM version; layout world coordinates only change
    // on release, snapped to the 20-unit grid.
    let drag_pos: Option<(String, f32, f32)> = match &s.drag {
        Some(DragState::MonitorMove { id, moved: true, cur_left, cur_top, .. }) => Some((id.clone(), *cur_left, *cur_top)),
        _ => None,
    };
    let drag_id = drag_pos.as_ref().map(|p| p.0.clone());
    // Layout math mirrors the original stage exactly.
    let items: Vec<(crate::monitors::MonitorInfo, f32, f32)> = s
        .app
        .monitors
        .iter()
        .map(|m| {
            let ov = s.app.settings.layout.get(&m.id);
            let vx = ov.map(|p| p[0]).unwrap_or(m.left as f32);
            let vy = ov.map(|p| p[1]).unwrap_or(m.top as f32);
            (m.clone(), vx, vy)
        })
        .collect();
    if items.is_empty() {
        g.text_c(stage.x + stage.w * 0.5, stage.y + 110.0, "No active displays found", 14.0, 600, TEXT, UI_FONT);
        g.text_c(stage.x + stage.w * 0.5, stage.y + 136.0, "Reconnect a screen, then reopen Glasspaper from the tray.", 12.5, 450, TEXT2, UI_FONT);
    } else {
        let min_x = items.iter().map(|i| i.1).fold(f32::INFINITY, f32::min);
        let max_x = items.iter().map(|i| i.1 + i.0.width as f32).fold(f32::NEG_INFINITY, f32::max);
        let min_y = items.iter().map(|i| i.2).fold(f32::INFINITY, f32::min);
        let max_y = items.iter().map(|i| i.2 + i.0.height as f32).fold(f32::NEG_INFINITY, f32::max);
        let world_w = (max_x - min_x).max(1.0);
        let world_h = (max_y - min_y).max(1.0);
        let scale = ((stage.w - 64.0) / world_w).min((stage.h - 66.0) / world_h);
        let total_w = world_w * scale;
        let total_h = world_h * scale;
        let origin_x = stage.x + (stage.w - total_w) * 0.5 - min_x * scale;
        let origin_y = stage.y + (stage.h - total_h - 22.0) * 0.5 + 2.0 - min_y * scale;
        // Draw the actively dragged tile last so it floats above the others.
        let mut order: Vec<usize> = (0..items.len()).filter(|&i| Some(items[i].0.id.as_str()) != drag_id.as_deref()).collect();
        order.extend((0..items.len()).filter(|&i| Some(items[i].0.id.as_str()) == drag_id.as_deref()));
        for idx in order {
            let (m, vx, vy) = &items[idx];
            let left = origin_x + vx * scale;
            let top = origin_y + vy * scale;
            let tile_w = (m.width as f32 * scale).max(84.0);
            let tile_h = (m.height as f32 * scale).max(48.0);
            let dragging = drag_id.as_deref() == Some(m.id.as_str());
            let mut tile = Rect::new(left, top, tile_w, tile_h);
            if dragging {
                if let Some(pos) = &drag_pos {
                    tile.x = pos.1;
                    tile.y = pos.2;
                }
            }
            let d = s.app.display(&m.id);
            let selected = m.id == s.selected_monitor;
            let hover_tile = s.hover(tile) && s.modal.is_none();
            let bg = d.backdrop.clone();
            let wp = if bg.is_some() { None } else { d.wallpaper.clone() };
            let empty = bg.is_none() && wp.is_none();
            s.monitor_scales.insert(m.id.clone(), scale);
            s.monitor_rects.push((m.id.clone(), tile));

            // Monitor shadow, stand stub.
            drop_fake_shadow(g, tile, 12.0, if dragging { 24.0 } else { 16.0 }, if dragging { 14.0 } else { 8.0 }, if dragging { 0.62 } else { 0.36 });
            g.fill_round(Rect::new(tile.x + tile.w * 0.39, tile.bottom() - 0.5, tile.w * 0.22, 5.0), 2.0, Col::hex(0x1a2030));
            // Frame.
            g.fill_gradient_angle(tile, 12.0, Col::hex(0x3a4259), Col::hex(0x0d1019), 155.0);
            g.fill_round(Rect::new(tile.x + 4.0, tile.y + 1.0, tile.w - 8.0, 1.0), 0.5, Col::white(0.22));
            // Focus ring.
            if dragging {
                g.stroke_round(tile.inset(-3.0, -3.0), 15.0, Col::new(124.0 / 255.0, 185.0 / 255.0, 1.0, 0.72), 2.2);
            } else if selected {
                g.stroke_round(tile.inset(-6.0, -6.0), 17.0, Col::new(111.0 / 255.0, 165.0 / 255.0, 1.0, 0.13), 5.0);
                g.stroke_round(tile.inset(-3.0, -3.0), 15.0, Col::new(124.0 / 255.0, 185.0 / 255.0, 1.0, 0.95), 2.0);
            } else if hover_tile {
                g.stroke_round(tile.inset(-3.0, -3.0), 15.0, Col::white(0.16), 2.0);
            }
            // Screen.
            let screen = tile.inset(4.0, 4.0);
            if let Some(b) = &bg {
                fill_backdrop(g, screen, 8.0, b);
            } else if let Some(path) = &wp {
                if let Some(bmp) = s.images.get(g, path, screen.w.round().max(1.0) as u32, screen.h.round().max(1.0) as u32, 8.0) {
                    draw_bitmap(g, &bmp, screen, 1.0);
                } else {
                    g.fill_gradient_angle(screen, 8.0, Col::hex(0x23324d), Col::hex(0x30264a), 140.0);
                }
            } else {
                g.fill_gradient_angle(screen, 8.0, Col::hex(0x1a2940), Col::hex(0x282140), 140.0);
            }
            // Mini live clock.
            draw_mini_clock(g, s, screen, m, &d);
            // Glass glare (subtle diagonal highlight across the top).
            g.fill_gradient_angle(Rect::new(screen.x, screen.y, screen.w, screen.h * 0.45), 8.0, Col::white(0.055), Col::white(0.0), 118.0);
            // Empty hint.
            if empty && !d.clock_enabled {
                draw_icon(g, Icon::Image, Rect::new(screen.x + screen.w * 0.5 - 10.0, screen.y + screen.h * 0.5 - 20.0, 20.0, 20.0), Col::white(0.62), 1.6);
                g.text_c(screen.x + screen.w * 0.5, screen.y + screen.h * 0.5 + 9.0, "Drop an image here", 11.0, 450, Col::white(0.62), UI_FONT);
            }
            // Name pill.
            let name = &m.label;
            let tw = g.text_width(name, 10.0, 600, UI_FONT);
            let pin_w = if m.is_primary { 5.0 + 5.0 } else { 0.0 };
            let pill_w = 7.0 + pin_w + tw + 7.0;
            let pr = Rect::new(screen.x + 8.0, screen.y + 8.0, pill_w, 19.5);
            g.fill_round(pr, 10.0, Col::new(6.0 / 255.0, 9.0 / 255.0, 17.0 / 255.0, 0.62));
            g.stroke_round(pr.inset(0.5, 0.5), 9.5, Col::white(0.15), 1.0);
            let mut tx = pr.x + 7.0;
            if m.is_primary {
                g.fill_circle(tx + 2.5, pr.y + 9.75, 4.0, Col::new(255.0 / 255.0, 207.0 / 255.0, 138.0 / 255.0, 0.18));
                g.fill_circle(tx + 2.5, pr.y + 9.75, 2.3, AMBER);
                tx += 10.0;
            }
            g.text(tx, pr.y + 9.75, name, 10.0, 600, Col::white(1.0), UI_FONT);
            // Caption under the tile.
            let lab_w = g.text_width(name, 10.5, 500, UI_FONT);
            let res = format!("{} x {}", m.width, m.height);
            let res_w = g.text_width(&res, 10.5, 400, UI_FONT);
            let total = lab_w + 6.0 + res_w;
            let cap_x = tile.x + (tile.w - total) * 0.5;
            let cap_y = tile.bottom() + 10.0 + 7.9;
            g.text(cap_x, cap_y, name, 10.5, 500, TEXT2, UI_FONT);
            g.text(cap_x + lab_w + 6.0, cap_y, &res, 10.5, 400, MUTED, UI_FONT);
            s.hit_rect(tile, Act::SelectMonitor(m.id.clone()), Some(DragKind::MonitorMove));
        }
    }
    // Restore page clip for the rest of the page.
    s.hit_clip = Rect::new(SIDEBAR_W, 0.0, w_log - SIDEBAR_W, h_log);

    // ----- Background + inspector grid -----
    let grid_top = panel.bottom() + 16.0;
    let mut content_bottom = grid_top;
    if let Some(m) = s.selected() {
        let d = s.app.display(&m.id);
        let bg = d.backdrop.clone();
        let wp = if bg.is_some() { None } else { d.wallpaper.clone() };
        let tab = s.bg_tab_for(&m.id);
        let bg_text = if let Some(b) = &bg { backdrop_label(b) } else if let Some(p) = &wp { base_name(p) } else { String::new() };

        // Background panel height depends on the active tab.
        let body_h = match tab {
            BgTab::Image => 58.0 + 36.0,
            BgTab::Solid => 34.0,
            BgTab::Gradient => 58.0 + 14.0 + 58.0,
        };
        let bg_panel = Rect::new(CONTENT_X, grid_top, s.page_w, 1.0 + 15.0 + 42.0 + 14.0 + body_h + 17.0 + 1.0);
        s.panel(g, bg_panel, 18.0);
        let bx = bg_panel.x + 18.0;
        let by = bg_panel.y + 1.0 + 15.0;
        // Head left.
        g.text(bx, by + 8.0, &format!("Background for {}", m.label), 11.0, 600, MUTED, UI_FONT);
        g.text(bx, by + 16.5 + 2.0 + 11.0, "Pick what sits behind your icons", 15.0, 600, TEXT, UI_FONT);
        // Head right: segmented + hero thumbnail.
        let seg_w = {
            let labels = ["Image", "Solid colour", "Gradient"];
            let mut tw = 6.0 + 2.0;
            for l in labels { tw += g.text_width(l, 12.0, 550, UI_FONT) + 28.0 + 2.0; }
            tw - 2.0
        };
        let seg_x = bg_panel.right() - 18.0 - seg_w;
        let tab_idx = match tab { BgTab::Image => 0, BgTab::Solid => 1, BgTab::Gradient => 2 };
        s.hit_clip = Rect::new(bg_panel.x, bg_panel.y, bg_panel.w, bg_panel.h);
        s.segmented(g, seg_x, by + 3.0, &["Image", "Solid colour", "Gradient"], tab_idx, 14.0, |i| Act::BgTab(match i { 0 => BgTab::Image, 1 => BgTab::Solid, _ => BgTab::Gradient }));
        let hero = Rect::new(seg_x - 12.0 - 78.0, by + 0.5, 78.0, 42.0);
        if let Some(b) = &bg {
            fill_backdrop(g, hero, 10.0, b);
        } else if let Some(p) = &wp {
            g.fill_gradient_angle(hero, 10.0, Col::hex(0x243556), Col::hex(0x2c2448), 140.0);
            if let Some(bmp) = s.images.get(g, p, 78, 42, 10.0) {
                draw_bitmap(g, &bmp, hero, 1.0);
            }
        } else {
            g.fill_gradient_angle(hero, 10.0, Col::hex(0x243556), Col::hex(0x2c2448), 140.0);
        }
        g.stroke_round(hero.inset(0.5, 0.5), 9.5, Col::white(0.18), 1.0);
        let _ = s.hit(hero, Act::BgTab(tab)); // hero click keeps tab; simple no-op

        // Body.
        let body_top = by + 42.0 + 14.0;
        match tab {
            BgTab::Image => {
                let note_x = bx;
                let name = wp.as_ref().map(|p| base_name(p)).unwrap_or_else(|| "No image chosen for this display".into());
                g.text(note_x, body_top + 9.0, &name, 12.5, 550, TEXT, UI_FONT);
                let desc = "Drop an image from Explorer straight onto a display tile above, or choose a file here.";
                g.text(note_x, body_top + 9.0 + 14.5 + 9.6, desc, 11.5, 450, MUTED, UI_FONT);
                g.text(note_x, body_top + 9.0 + 14.5 + 17.25 + 9.6, "JPG, PNG, WebP, BMP, GIF or TIFF.", 11.5, 450, MUTED, UI_FONT);
                // Buttons row (right aligned, vertically centred with the note).
                let has_original = s.app.settings.original_wallpapers.contains_key(&m.id);
                let clear_w = g.text_width("Clear", 11.5, 550, UI_FONT) + 20.0;
                let choose_w = 20.0 + 14.0 + 7.0 + g.text_width("Choose image", 11.5, 650, UI_FONT);
                let restore_w = g.text_width("Restore original", 11.5, 550, UI_FONT) + 20.0;
                let row_right = bg_panel.right() - 18.0;
                let row_cy = body_top + 29.0;
                let clear_r = Rect::new(row_right - clear_w, row_cy - 14.5, clear_w, 29.0);
                let restore_x = clear_r.x - 7.0 - restore_w;
                let choose_r = Rect::new(if has_original { restore_x - 7.0 } else { clear_r.x - 7.0 } - choose_w, row_cy - 14.5, choose_w, 29.0);
                s.button(g, choose_r, "Choose image", BtnStyle::Primary, true, Act::ChooseWallpaper(m.id.clone()));
                if has_original {
                    s.button(g, Rect::new(restore_x, row_cy - 14.5, restore_w, 29.0), "Restore original", BtnStyle::Normal, true, Act::RestoreOriginal(m.id.clone()));
                }
                s.button(g, clear_r, "Clear", BtnStyle::Normal, bg.is_some() || wp.is_some(), Act::ClearWallpaper(m.id.clone()));
                // Per-monitor scaling mode for image wallpapers.
                let fit_y = body_top + 58.0 + 8.0;
                g.text(bx, fit_y + 13.0, "Image fit", 11.5, 550, MUTED, UI_FONT);
                let fit = crate::settings::normalize_fit(&d.fit);
                let fit_idx = crate::settings::FIT_MODES.iter().position(|f| *f == fit).unwrap_or(0);
                s.segmented(g, bx + 68.0, fit_y, &["Fill", "Fit", "Center", "Stretch"], fit_idx, 11.0, |i| {
                    Act::SetFit(m.id.clone(), crate::settings::FIT_MODES[i].to_string())
                });
            }
            BgTab::Solid => {
                let active_color = if let Some(b) = &bg { if b.kind == "solid" { b.colors.first().cloned().unwrap_or_default().to_uppercase() } else { String::new() } } else { String::new() };
                let row_y = body_top + 2.0;
                g.text(bx, row_y + 17.0, "Colour", 11.5, 500, MUTED, UI_FONT);
                let mut sx = bx + 46.0 + 14.0;
                for (name, hex) in SOLID_PRESETS {
                    let r = Rect::new(sx, row_y + 3.5, 27.0, 27.0);
                    let hov = s.hover(r);
                    g.fill_round(r, 8.0, Col::parse(hex).unwrap_or(Col::BLACK));
                    let active = active_color.eq_ignore_ascii_case(hex);
                    if active {
                        g.stroke_round(r.inset(-2.0, -2.0), 10.0, Col::white(0.95), 2.0);
                    } else {
                        g.stroke_round(r.inset(0.5, 0.5), 7.5, if hov { Col::white(0.5) } else { Col::white(0.14) }, 1.0);
                    }
                    s.hit(r, Act::BgSolid(hex.into()));
                    let _ = name;
                    sx += 27.0 + 8.0;
                }
                // Custom colour chip (rainbow conic approximation).
                let cr = Rect::new(sx, row_y + 3.5, 27.0, 27.0);
                let cur = if active_color.is_empty() { "#1E293B" } else { active_color.as_str() };
                g.fill_round(cr, 8.0, Col::parse(cur).unwrap_or(Col::hex(0x1E293B)));
                g.stroke_round(cr.inset(0.5, 0.5), 7.5, Col::white(0.45), 1.5);
                s.hit(cr, Act::BgSolidCustom);
                sx += 27.0 + 12.0;
                let hint = if active_color.is_empty() { "Pick a swatch or a custom colour".to_string() } else { active_color.clone() };
                g.text(sx, row_y + 17.0, &hint, 11.0, 500, MUTED, UI_FONT);
            }
            BgTab::Gradient => {
                let cur = bg.clone().filter(|b| b.kind == "gradient").unwrap_or_else(|| Backdrop { kind: "gradient".into(), colors: vec![DEFAULT_GRADIENT.1.into(), DEFAULT_GRADIENT.2.into()], angle: DEFAULT_GRADIENT.3 });
                let grid_w = bg_panel.w - 36.0;
                let tw = (grid_w - 9.0 * 7.0) / 8.0;
                for (i, p) in GRADIENT_PRESETS.iter().enumerate() {
                    let r = Rect::new(bx + i as f32 * (tw + 9.0), body_top + 2.0, tw, 58.0);
                    let hov = s.hover(r);
                    let active = cur.colors.first().map(|c| c.eq_ignore_ascii_case(p.1)).unwrap_or(false) && cur.colors.get(1).map(|c| c.eq_ignore_ascii_case(p.2)).unwrap_or(false) && (cur.angle.round() - p.3).abs() < 0.5;
                    g.fill_gradient_angle(r, 12.0, Col::parse(p.1).unwrap_or(Col::BLACK), Col::parse(p.2).unwrap_or(Col::BLACK), p.3);
                    if active {
                        g.stroke_round(r.inset(-1.0, -1.0), 13.0, Col::white(1.0), 2.0);
                        g.stroke_round(r.inset(-4.0, -4.0), 15.0, Col::new(120.0 / 255.0, 183.0 / 255.0, 1.0, 0.36), 3.0);
                    } else {
                        g.stroke_round(r.inset(0.0, 0.0), 11.0, Col::white(if hov { 0.34 } else { 0.14 }), 2.0);
                    }
                    let name = p.0;
                    let nw = g.text_width(name, 9.5, 600, UI_FONT) + 12.0;
                    let nr = Rect::new(r.x + 7.0, r.bottom() - 5.0 - 17.0, nw, 17.0);
                    g.fill_round(nr, 8.5, Col::new(6.0 / 255.0, 9.0 / 255.0, 17.0 / 255.0, 0.50));
                    g.text(nr.x + 6.0, nr.y + 8.5, name, 9.5, 600, Col::white(1.0), UI_FONT);
                    s.hit(r, Act::BgGradPreset(i));
                }
                // Custom row: From / To color chips + angle slider.
                let cy = body_top + 58.0 + 14.0 + 17.0;
                let mut x = bx;
                let c0 = cur.colors.first().cloned().unwrap_or_else(|| DEFAULT_GRADIENT.1.into());
                let c1 = cur.colors.get(1).cloned().unwrap_or_else(|| DEFAULT_GRADIENT.2.into());
                for (label, hex, act) in [("From", c0.clone(), Act::BgGradFrom), ("To", c1.clone(), Act::BgGradTo)] {
                    let lw = g.text_width(label, 11.5, 500, UI_FONT);
                    g.text(x, cy, label, 11.5, 500, MUTED, UI_FONT);
                    x += lw + 8.0;
                    let chip = Rect::new(x, cy - 15.0, 30.0, 30.0);
                    g.fill_round(chip, 9.0, Col::parse(&hex).unwrap_or(Col::BLACK));
                    g.stroke_round(chip.inset(0.5, 0.5), 8.5, Col::white(0.24), 1.0);
                    s.hit(chip, act.clone());
                    x += 30.0 + 8.0;
                    let hw = g.text_width(&hex, 11.0, 650, UI_FONT);
                    g.text(x, cy, &hex, 11.0, 650, TEXT2, UI_FONT);
                    x += hw + 20.0;
                }
                // Angle control.
                let ax = x + 8.0;
                let label_x = ax;
                g.text(label_x, cy - 15.0, "Angle", 11.5, 500, MUTED, UI_FONT);
                let val = format!("{}°", cur.angle.round() as i32);
                let val_w = g.text_width(&val, 11.0, 650, UI_FONT) + 14.0;
                let badge = Rect::new(ax + 190.0, cy - 23.0, val_w, 19.0);
                g.fill_round(badge, 9.5, Col::white(0.08));
                g.text_c(badge.x + badge.w * 0.5, cy - 13.5, &val, 11.0, 650, TEXT2, UI_FONT);
                let track = Rect::new(ax, cy + 8.0, 190.0, 5.0);
                s.angle_track = track;
                s.slider(g, track, cur.angle, 0.0, 360.0);
                s.hit_rect(Rect::new(ax - 6.0, cy + 2.0, 202.0, 18.0), Act::BgTab(BgTab::Gradient), Some(DragKind::BgAngle));
            }
        }
        // Bottom two cards.
        let cards_top = bg_panel.bottom() + 16.0;
        let gap = 16.0;
        let c1w = (s.page_w - gap) * (1.06 / 2.0);
        let c2w = s.page_w - gap - c1w;
        let card_h = 154.0;
        let card1 = Rect::new(CONTENT_X, cards_top, c1w, card_h);
        let card2 = Rect::new(CONTENT_X + c1w + gap, cards_top, c2w, card_h);
        s.panel(g, card1, 18.0);
        s.panel(g, card2, 18.0);
        s.hit_clip = Rect::new(card1.x, card1.y, card1.w, card1.h);
        s.section_label(g, card1.x + 18.0, card1.y + 15.0, "Selected display");
        let thumb = Rect::new(card1.x + 18.0, card1.y + 15.0 + 28.5, 134.0, 86.0);
        if let Some(b) = &bg {
            fill_backdrop(g, thumb, 11.0, b);
        } else {
            g.fill_gradient_angle(thumb, 11.0, Col::hex(0x243556), Col::hex(0x2c2448), 140.0);
            if let Some(p) = &wp {
                if let Some(bmp) = s.images.get(g, p, 134, 86, 11.0) {
                    draw_bitmap(g, &bmp, thumb, 1.0);
                }
            } else {
                g.text_c(thumb.x + thumb.w * 0.5, thumb.y + thumb.h * 0.5, "No wallpaper", 10.5, 450, MUTED, UI_FONT);
            }
        }
        g.stroke_round(thumb.inset(0.5, 0.5), 10.5, Col::white(0.12), 1.0);
        let info_x = thumb.right() + 14.0;
        let info_w = card1.right() - 18.0 - info_x;
        let scale_pct = (m.dpi as f32 / 96.0 * 100.0).round() as i32;
        let title = &m.label;
        g.text(info_x, card1.y + 15.0 + 28.5 + 9.5, title, 14.0, 600, TEXT, UI_FONT);
        if m.is_primary {
            let tw = g.text_width(title, 14.0, 600, UI_FONT);
            let chip_w = g.text_width("Primary", 10.0, 600, UI_FONT) + 14.0;
            let cr = Rect::new(info_x + tw + 7.0, card1.y + 15.0 + 28.5 + 9.5 - 9.5, chip_w, 19.0);
            g.fill_round(cr, 9.5, Col::new(255.0 / 255.0, 201.0 / 255.0, 124.0 / 255.0, 0.12));
            g.stroke_round(cr.inset(0.5, 0.5), 9.0, Col::new(255.0 / 255.0, 201.0 / 255.0, 124.0 / 255.0, 0.22), 1.0);
            g.text(cr.x + 7.0, cr.y + 9.5, "Primary", 10.0, 600, Col::hex(0xffe2b4), UI_FONT);
        }
        g.text(info_x, card1.y + 15.0 + 28.5 + 9.5 + 13.5, &format!("{} x {}, {}% scale", m.width, m.height, scale_pct), 11.5, 450, MUTED, UI_FONT);
        let path_text = if bg_text.is_empty() { "No background chosen yet. Drop an image here, or pick a colour or gradient below.".to_string() } else { bg_text.clone() };
        let path_line = if g.text_width(&path_text, 11.5, 450, UI_FONT) > info_w { ellipsize(g, &path_text, 11.5, 450, info_w) } else { path_text };
        g.text_in(Rect::new(info_x, card1.y + 15.0 + 28.5 + 9.5 + 30.0 - 8.6, info_w, 17.2), &path_line, 11.5, 450, TEXT2, 0, UI_FONT);
        let clear_w = g.text_width("Clear", 11.5, 550, UI_FONT) + 20.0;
        let choose_w = 20.0 + 14.0 + 7.0 + g.text_width("Choose image", 11.5, 650, UI_FONT);
        let brow_y = card1.y + 15.0 + 28.5 + 9.5 + 30.0 + 17.2 + 10.0;
        s.button(g, Rect::new(info_x, brow_y, choose_w, 29.0), "Choose image", BtnStyle::Primary, true, Act::ChooseWallpaper(m.id.clone()));
        s.button(g, Rect::new(info_x + choose_w + 7.0, brow_y, clear_w, 29.0), "Clear", BtnStyle::Normal, bg.is_some() || wp.is_some(), Act::ClearWallpaper(m.id.clone()));

        // Clock-on-display card.
        s.hit_clip = Rect::new(card2.x, card2.y, card2.w, card2.h);
        s.section_label(g, card2.x + 18.0, card2.y + 15.0, "Clock on this display");
        let cty = card2.y + 15.0 + 28.5 + 9.5;
        g.text(card2.x + 18.0, cty, "Show the desktop clock", 13.0, 600, TEXT, UI_FONT);
        g.text(card2.x + 18.0, cty + 15.0, "Frameless, click-through and drawn behind desktop icons.", 11.5, 450, MUTED, UI_FONT);
        let sw = Rect::new(card2.right() - 18.0 - 38.0, cty - 8.0, 38.0, 22.0);
        s.switch(g, sw, d.clock_enabled, Act::ToggleClock(m.id.clone()));
        // Quick meta box.
        let meta_top = cty + 15.0 + 13.0;
        let meta_w = card2.w - 36.0;
        let summary = s.clock_summary(d.clock_enabled);
        let lines = s.wrap_lines(g, &summary, 11.5, 450, meta_w - 24.0);
        let meta_h = 9.0 + lines.len() as f32 * 17.25 + 9.0 - 2.0;
        let meta = Rect::new(card2.x + 18.0, meta_top, meta_w, meta_h);
        g.fill_round(meta, 10.0, Col::new(5.0 / 255.0, 8.0 / 255.0, 16.0 / 255.0, 0.34));
        g.stroke_round(meta.inset(0.5, 0.5), 9.5, Col::white(0.06), 1.0);
        for (i, line) in lines.iter().enumerate() {
            g.text(meta.x + 11.0, meta.y + 7.0 + i as f32 * 17.25 + 8.6, line, 11.5, 450, TEXT2, UI_FONT);
        }
        let oc_label = "Open clock settings";
        let oc_w = 20.0 + 14.0 + 7.0 + g.text_width(oc_label, 11.5, 550, UI_FONT);
        s.button(g, Rect::new(card2.x + 18.0, meta.bottom() + 11.0, oc_w, 29.0), oc_label, BtnStyle::Normal, true, Act::OpenClock(m.id.clone()));
        content_bottom = cards_top + card_h;
    }
    content_bottom + 26.0
}

fn ellipsize(g: &mut Gfx, text: &str, size: f32, weight: u32, max_w: f32) -> String {
    if g.text_width(text, size, weight, UI_FONT) <= max_w {
        return text.to_string();
    }
    let mut s: String = text.to_string();
    while s.chars().count() > 2 && g.text_width(&format!("{s}…"), size, weight, UI_FONT) > max_w {
        s.pop();
    }
    format!("{s}…")
}

fn draw_modal(g: &mut Gfx, s: &mut UiState, w_log: f32, h_log: f32) {
    let modal = s.modal.clone();
    let Some(modal) = modal else { return };
    match modal {
        Modal::SaveProfile { name } | Modal::RenameProfile { name, .. } => {
            let title = if matches!(s.modal, Some(Modal::SaveProfile { .. })) { "Save current setup" } else { "Rename profile" };
            let body = if matches!(s.modal, Some(Modal::SaveProfile { .. })) { "Give this look a name. It captures wallpapers, per-display backgrounds and the clock style." } else { "Choose a new name for this profile." };
            let m = Rect::new((w_log - 460.0) * 0.5, (h_log - 230.0) * 0.5, 460.0, 230.0);
            g.fill_round(m, 20.0, Col::hex(0x111727));
            g.stroke_round(m.inset(0.5, 0.5), 19.5, Col::white(0.12), 1.0);
            g.text(m.x + 24.0, m.y + 24.0 + 11.0, title, 17.0, 600, TEXT, UI_FONT);
            let blines = s.wrap_lines(g, body, 12.0, 450, m.w - 48.0);
            for (i, l) in blines.iter().enumerate() {
                g.text(m.x + 24.0, m.y + 24.0 + 31.0 + i as f32 * 18.0 + 9.0, l, 12.0, 450, TEXT2, UI_FONT);
            }
            let input_y = m.y + 24.0 + 31.0 + blines.len() as f32 * 18.0 + 10.0;
            let input = Rect::new(m.x + 24.0, input_y, m.w - 48.0, 38.0);
            g.fill_round(input, 10.0, Col::new(0.0, 0.0, 0.0, 0.28));
            g.stroke_round(input.inset(0.5, 0.5), 9.5, Col::new(124.0 / 255.0, 185.0 / 255.0, 1.0, 0.65), 1.2);
            let shown = if name.is_empty() { "e.g. Late night".to_string() } else { name.clone() };
            g.text_in(input.inset(12.0, 0.0), &shown, 13.0, 500, if name.is_empty() { MUTED } else { TEXT }, 0, UI_FONT);
            let ok_label = if matches!(s.modal, Some(Modal::SaveProfile { .. })) { "Save profile" } else { "Rename" };
            let bw = g.text_width(ok_label, 12.5, 650, UI_FONT) + 30.0;
            let ok_r = Rect::new(m.right() - 24.0 - bw, m.bottom() - 24.0 - 34.0, bw, 34.0);
            let cancel_w = g.text_width("Cancel", 12.5, 550, UI_FONT) + 28.0;
            let cancel_r = Rect::new(ok_r.x - 8.0 - cancel_w, ok_r.y, cancel_w, 34.0);
            s.button(g, cancel_r, "Cancel", BtnStyle::Normal, true, Act::ModalCancel);
            s.button(g, ok_r, ok_label, BtnStyle::Primary, true, Act::ModalConfirm);
        }
        Modal::DeleteProfile { name, .. } => {
            let m = Rect::new((w_log - 420.0) * 0.5, (h_log - 190.0) * 0.5, 420.0, 190.0);
            g.fill_round(m, 20.0, Col::hex(0x111727));
            g.stroke_round(m.inset(0.5, 0.5), 19.5, Col::white(0.12), 1.0);
            g.text(m.x + 24.0, m.y + 24.0 + 11.0, "Delete profile?", 17.0, 600, TEXT, UI_FONT);
            let txt = format!("“{name}” will be removed. Your current wallpapers and clock stay as they are.");
            let lines = s.wrap_lines(g, &txt, 12.0, 450, m.w - 48.0);
            for (i, l) in lines.iter().enumerate() {
                g.text(m.x + 24.0, m.y + 60.0 + i as f32 * 18.0 + 9.0, l, 12.0, 450, TEXT2, UI_FONT);
            }
            let bw = g.text_width("Delete", 12.5, 650, UI_FONT) + 30.0;
            let dr = Rect::new(m.right() - 24.0 - bw, m.bottom() - 24.0 - 34.0, bw, 34.0);
            let cancel_w = g.text_width("Cancel", 12.5, 550, UI_FONT) + 28.0;
            let cancel_r = Rect::new(dr.x - 8.0 - cancel_w, dr.y, cancel_w, 34.0);
            s.button(g, cancel_r, "Cancel", BtnStyle::Normal, true, Act::ModalCancel);
            s.button(g, dr, "Delete", BtnStyle::Danger, true, Act::ModalConfirm);
        }
        Modal::FontPicker { query, scroll } => {
            let m = Rect::new((w_log - 520.0) * 0.5, (h_log - 560.0) * 0.5, 520.0, 560.0);
            g.fill_round(m, 20.0, Col::hex(0x111727));
            g.stroke_round(m.inset(0.5, 0.5), 19.5, Col::white(0.12), 1.0);
            g.text(m.x + 24.0, m.y + 24.0 + 11.0, "Choose a font", 17.0, 600, TEXT, UI_FONT);
            let close_r = Rect::new(m.right() - 24.0 - 28.0, m.y + 24.0 - 4.0, 28.0, 28.0);
            // search box
            let search = Rect::new(m.x + 24.0, m.y + 62.0, m.w - 48.0, 38.0);
            g.fill_round(search, 10.0, Col::new(0.0, 0.0, 0.0, 0.28));
            g.stroke_round(search.inset(0.5, 0.5), 9.5, Col::white(0.09), 1.0);
            draw_icon(g, Icon::Search, Rect::new(search.x + 12.0, search.y + 11.0, 16.0, 16.0), MUTED, 1.6);
            let shown = if query.is_empty() { "Search fonts".to_string() } else { query.clone() };
            g.text_in(Rect::new(search.x + 36.0, search.y, search.w - 46.0, search.h), &shown, 13.0, 500, if query.is_empty() { MUTED } else { TEXT }, 0, UI_FONT);
            let list = Rect::new(m.x + 16.0, m.y + 112.0, m.w - 32.0, m.h - 136.0);
            s.font_list_rect = list;
            s.font_row_h = 40.0;
            g.push_clip(list);
            let q = query.to_lowercase();
            let filtered: Vec<String> = s.app.fonts.iter().filter(|f| q.is_empty() || f.to_lowercase().contains(&q)).cloned().collect();
            let current_family = s.app.settings.clock.font_family.clone();
            let mut y = list.y - scroll;
            for fam in &filtered {
                let row = Rect::new(list.x, y, list.w, 38.0);
                if row.bottom() > list.y && row.y < list.bottom() {
                    let hov = row.contains(s.mouse.0, s.mouse.1) && list.contains(s.mouse.0, s.mouse.1);
                    let active = fam.eq_ignore_ascii_case(&current_family);
                    if active {
                        g.fill_round(row.inset(0.0, 1.0), 10.0, Col::new(124.0 / 255.0, 185.0 / 255.0, 1.0, 0.14));
                        g.stroke_round(row.inset(0.5, 1.5), 9.5, Col::new(124.0 / 255.0, 185.0 / 255.0, 1.0, 0.30), 1.0);
                    } else if hov {
                        g.fill_round(row.inset(0.0, 1.0), 10.0, Col::white(0.055));
                    }
                    g.text_in(Rect::new(row.x + 12.0, row.y, row.w * 0.48, row.h), fam, 13.0, 550, TEXT, 0, UI_FONT);
                    g.text_in(Rect::new(row.x + row.w * 0.48, row.y, row.w * 0.46, row.h), "12:59", 13.0, 500, TEXT2, 2, fam);
                    if active {
                        draw_icon(g, Icon::Check, Rect::new(row.right() - 24.0, row.y + 12.0, 14.0, 14.0), ACCENT, 1.8);
                    }
                    s.hit(intersect(row, list), Act::PickFont(fam.clone()));
                }
                y += 40.0;
            }
            if filtered.is_empty() {
                g.text_c(list.x + list.w * 0.5, list.y + 40.0, "No fonts match that search.", 12.0, 450, MUTED, UI_FONT);
            }
            g.pop_clip();
            // drag-to-scroll overlay for the list
            let _ = close_r;
        }
        Modal::Message { .. } => {}
    }
}

include!("ui_more.rs");
