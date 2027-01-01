use std::path::PathBuf;

use crate::platform::Capabilities;
use egui::{Color32, CornerRadius, FontId, Frame, Margin, RichText, Stroke, Ui, vec2};
use egui_phosphor::regular as icon;
use track_core::Shape;

use crate::{
    ask::Job,
    files::Format,
    settings::{Background, Settings, TEXT_SIZES, Theme, Tool, WIDTHS},
};

pub const ACCENT: Color32 = Color32::from_rgb(214, 60, 34);

const SWATCHES: [([u8; 3], &str); 6] = [
    ([229, 72, 45], "Red"),
    ([255, 208, 0], "Yellow"),
    ([38, 160, 90], "Green"),
    ([36, 110, 224], "Blue"),
    ([24, 25, 27], "Black"),
    ([255, 255, 255], "White"),
];

const TOOLS: [(Tool, &str, &str, egui::Key); 9] = [
    (Tool::Select, icon::CURSOR, "Select and move", egui::Key::V),
    (Tool::Pen, icon::PENCIL_SIMPLE, "Pen", egui::Key::P),
    (Tool::Highlighter, icon::HIGHLIGHTER, "Highlighter", egui::Key::H),
    (Tool::Eraser, icon::ERASER, "Eraser", egui::Key::E),
    (Tool::Shape(Shape::Line), icon::LINE_SEGMENT, "Line", egui::Key::L),
    (Tool::Shape(Shape::Arrow), icon::ARROW_UP_RIGHT, "Arrow", egui::Key::A),
    (Tool::Shape(Shape::Rectangle), icon::RECTANGLE, "Rectangle", egui::Key::R),
    (Tool::Shape(Shape::Ellipse), icon::CIRCLE, "Ellipse", egui::Key::O),
    (Tool::Text, icon::TEXT_T, "Text", egui::Key::T),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Undo,
    Redo,
    Clear,
    DeleteSelected,
    ResetView,
    Export(Format),
    ToggleAnnotation,
    ToggleInteraction,
    Escape,
    MoveToolbar(egui::Vec2),
    ApplyHotkeys,
    RequestKeyAccess,
    ChooseArea,
    Reveal(PathBuf),
    ToggleVoice,
    OpenAsk,
    Ask(Job),
    Find,
}

pub struct Status<'a> {
    pub capabilities: Capabilities,
    pub displays: &'a [String],
    pub can_undo: bool,
    pub can_redo: bool,
    pub zoom: f32,
    pub message: Option<&'a (String, Option<PathBuf>)>,
    pub languages: &'a [(String, String)],
    pub listening: bool,
}

pub fn install_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::empty();
    let font = egui::FontData::from_static(epaint_default_fonts::UBUNTU_LIGHT);
    fonts.font_data.insert("Ubuntu-Light".into(), font.into());
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.insert(family, vec!["Ubuntu-Light".into()]);
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
    for (theme, mut v, paper, panel, control, text) in [
        (egui::Theme::Light, egui::Visuals::light(), 0xFB, 0xF0, 0xE2, 0x22),
        (egui::Theme::Dark, egui::Visuals::dark(), 0x1C, 0x27, 0x38, 0xE6),
    ] {
        let grey = |l: u8| Color32::from_rgb(l, l.saturating_sub(1), l.saturating_sub(3));
        v.extreme_bg_color = grey(paper);
        v.panel_fill = grey(panel);
        v.window_fill = grey(panel);
        v.override_text_color = Some(grey(text));
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.widgets.inactive.weak_bg_fill = grey(control);
        v.widgets.inactive.bg_fill = grey(control);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, grey(control));
        ctx.set_visuals_of(theme, v);
    }
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(6.0, 6.0);
        style.spacing.button_padding = vec2(8.0, 4.0);
        style.interaction.tooltip_delay = 0.4;
    });
}

pub fn paper(ctx: &egui::Context) -> Color32 {
    ctx.global_style().visuals.extreme_bg_color
}

pub fn shortcuts(ctx: &egui::Context, settings: &mut Settings, commands: &mut Vec<Command>) {
    use egui::{Key, Modifiers};
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        commands.push(Command::Escape);
    }
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
            commands.push(Command::Redo);
        }
        if i.consume_key(Modifiers::COMMAND, Key::Z) {
            commands.push(Command::Undo);
        }
        if i.consume_key(Modifiers::COMMAND, Key::Num0) {
            commands.push(Command::ResetView);
        }
        if i.consume_key(Modifiers::COMMAND, Key::E) {
            commands.push(Command::Export(Format::Png));
        }
        if i.consume_key(Modifiers::COMMAND, Key::Backspace) {
            commands.push(Command::Clear);
        }
        if i.consume_key(Modifiers::NONE, Key::Backspace)
            || i.consume_key(Modifiers::NONE, Key::Delete)
        {
            commands.push(Command::DeleteSelected);
        }
        if i.consume_key(Modifiers::COMMAND, Key::F) {
            commands.push(Command::Find);
        }
        if i.consume_key(Modifiers::NONE, Key::I) {
            commands.push(Command::OpenAsk);
        }
        if i.consume_key(Modifiers::NONE, Key::M) {
            commands.push(Command::ToggleVoice);
        }
        if i.consume_key(Modifiers::NONE, Key::F) {
            settings.finger_drawing = !settings.finger_drawing;
        }
        const DIGITS: [Key; 6] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];
        for (key, (color, _)) in DIGITS.into_iter().zip(SWATCHES) {
            if i.consume_key(Modifiers::NONE, key) {
                settings.brush_mut().color = color;
            }
        }
        for (tool, _, _, key) in TOOLS {
            if i.consume_key(Modifiers::NONE, key) {
                settings.tool = tool;
            }
        }
    });
}

fn keys(text: &str) -> String {
    if cfg!(target_os = "macos") { text.to_owned() } else { text.replace("Cmd", "Ctrl") }
}

pub fn icon_button(ui: &mut Ui, glyph: &str, name: &str, selected: bool) -> egui::Response {
    let text = RichText::new(glyph).font(FontId::proportional(19.0));
    let text = if selected { text.color(Color32::WHITE) } else { text };
    let button = egui::Button::new(text)
        .min_size(vec2(32.0, 32.0))
        .corner_radius(6)
        .fill(if selected { ACCENT } else { Color32::TRANSPARENT });
    let response = ui.add(button).on_hover_text(name);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, name)
    });
    response
}

fn tool_buttons(ui: &mut Ui, settings: &mut Settings) {
    for (tool, glyph, name, key) in TOOLS {
        let name = format!("{name} ({})", key.name());
        if icon_button(ui, glyph, &name, settings.tool == tool).clicked() {
            settings.tool = tool;
        }
    }
}

fn swatches(ui: &mut Ui, settings: &mut Settings) {
    let current = settings.brush().color;
    for (color, name) in SWATCHES {
        let (rect, response) = ui.allocate_exact_size(vec2(22.0, 28.0), egui::Sense::click());
        let [r, g, b] = color;
        let outline = ui.visuals().text_color();
        ui.painter().circle(
            rect.center(),
            7.5,
            Color32::from_rgb(r, g, b),
            (1.0, outline.gamma_multiply(0.35)),
        );
        if color == current || response.has_focus() {
            ui.painter().circle_stroke(rect.center(), 10.0, (1.5, outline));
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, color == current, name)
        });
        if response.on_hover_text(name).clicked() {
            settings.brush_mut().color = color;
        }
    }
}

fn size_slider(ui: &mut Ui, settings: &mut Settings) {
    let (value, range, name) = match settings.tool {
        Tool::Eraser => (&mut settings.eraser_width, WIDTHS, "Eraser size"),
        Tool::Text => (&mut settings.text_size, TEXT_SIZES, "Text size"),
        _ => (&mut settings.brush_mut().width, WIDTHS, "Stroke width"),
    };
    ui.spacing_mut().slider_width = 90.0;
    ui.add(egui::Slider::new(value, range).logarithmic(true).fixed_decimals(0)).on_hover_text(name);
}

fn history_buttons(ui: &mut Ui, status: &Status, commands: &mut Vec<Command>) {
    for (enabled, glyph, name, command) in [
        (status.can_undo, icon::ARROW_U_UP_LEFT, "Undo (Cmd+Z)", Command::Undo),
        (status.can_redo, icon::ARROW_U_UP_RIGHT, "Redo (Cmd+Shift+Z)", Command::Redo),
        (true, icon::TRASH, "Clear all (Cmd+Backspace)", Command::Clear),
    ] {
        ui.add_enabled_ui(enabled, |ui| {
            if icon_button(ui, glyph, &keys(name), false).clicked() {
                commands.push(command);
            }
        });
    }
}

fn voice_button(ui: &mut Ui, status: &Status, commands: &mut Vec<Command>) {
    if status.capabilities.speech
        && icon_button(ui, icon::MICROPHONE, "Write by voice (M)", status.listening).clicked()
    {
        commands.push(Command::ToggleVoice);
    }
}

fn ask_button(ui: &mut Ui, commands: &mut Vec<Command>) {
    if icon_button(ui, icon::CHAT_TEXT, "Ask AI (I)", false).clicked() {
        commands.push(Command::OpenAsk);
    }
}

fn message(ui: &mut Ui, status: &Status, commands: &mut Vec<Command>) {
    let Some((text, file)) = status.message else { return };
    let show = if cfg!(target_os = "macos") { "Show in Finder" } else { "Show in folder" };
    ui.add(egui::Label::new(text).truncate());
    if let Some(file) = file
        && ui.link(show).clicked()
    {
        commands.push(Command::Reveal(file.clone()));
    }
}

pub fn canvas_panels(
    ui: &mut Ui,
    settings: &mut Settings,
    settings_open: &mut bool,
    status: &Status,
    commands: &mut Vec<Command>,
) {
    let frame = Frame::new().fill(ui.visuals().panel_fill).inner_margin(Margin::symmetric(10, 6));
    egui::Panel::top("top").frame(frame).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            let annotate = format!("{}  Draw on screen", icon::MONITOR);
            if ui.button(annotate).on_hover_text(&settings.hotkeys.annotate).clicked() {
                commands.push(Command::ToggleAnnotation);
            }
            ui.menu_button(format!("{}  Export", icon::EXPORT), |ui| {
                for (name, format) in
                    [("PNG, transparent", Format::Png), ("SVG", Format::Svg), ("PDF", Format::Pdf)]
                {
                    if ui.button(name).clicked() {
                        commands.push(Command::Export(format));
                    }
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, icon::GEAR, "Settings", *settings_open).clicked() {
                    *settings_open = !*settings_open;
                }
                if icon_button(ui, icon::MAGNIFYING_GLASS, &keys("Find (Cmd+F)"), false).clicked() {
                    commands.push(Command::Find);
                }
                let zoom = format!("{:.0}%", status.zoom * 100.0);
                if ui.button(zoom).on_hover_text(keys("Reset the view (Cmd+0)")).clicked() {
                    commands.push(Command::ResetView);
                }
            });
        });
    });
    egui::Panel::bottom("options").frame(frame).show(ui, |ui| {
        ui.horizontal(|ui| {
            swatches(ui, settings);
            if settings.tool != Tool::Eraser {
                ui.color_edit_button_srgb(&mut settings.brush_mut().color)
                    .on_hover_text("Custom color");
            }
            ui.separator();
            size_slider(ui, settings);
            if !matches!(settings.tool, Tool::Eraser | Tool::Select) {
                let opacity = &mut settings.brush_mut().opacity;
                let slider = egui::Slider::new(opacity, 0.05..=1.0)
                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                    .custom_parser(|s| Some(s.trim_end_matches('%').parse::<f64>().ok()? / 100.0));
                ui.add(slider).on_hover_text("Opacity");
            }
            ui.separator();
            if status.message.is_some() {
                message(ui, status, commands);
            } else if settings.finger_drawing {
                ui.label("The trackpad is the drawing area. Esc gives the cursor back.");
            }
        });
    });
    egui::Panel::left("tools").frame(frame).resizable(false).exact_size(52.0).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            tool_buttons(ui, settings);
            voice_button(ui, status, commands);
            ask_button(ui, commands);
            ui.separator();
            history_buttons(ui, status, commands);
        });
    });
    if *settings_open {
        let frame = frame.inner_margin(16);
        egui::Panel::right("settings").frame(frame).exact_size(290.0).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .show(ui, |ui| settings_panel(ui, settings, status, commands));
        });
    }
}

fn settings_panel(
    ui: &mut Ui,
    settings: &mut Settings,
    status: &Status,
    commands: &mut Vec<Command>,
) {
    let heading = |ui: &mut Ui, text: &str| {
        ui.add_space(14.0);
        ui.label(RichText::new(text).size(15.0).strong());
    };
    let can = status.capabilities;

    ui.label(RichText::new("Drawing").size(15.0).strong());
    ui.add_enabled(
        can.touch_positions,
        egui::Checkbox::new(&mut settings.finger_drawing, "Trackpad as drawing area (F)"),
    );
    ui.small(
        "Turns on for this canvas. To draw on the screen, use the shortcut below or press \
         Space twice. Hold the second press to choose the area.",
    );
    if ui.button("Choose area").clicked() {
        commands.push(Command::ChooseArea);
    }
    if !can.keys_in_other_apps {
        ui.small(
            "To use Space from other apps, allow TRACK under Input Monitoring in System \
             Settings, then reopen TRACK.",
        );
        if ui.button("Ask for permission").clicked() {
            commands.push(Command::RequestKeyAccess);
        }
    }
    ui.add_enabled(
        can.pressure,
        egui::Checkbox::new(&mut settings.use_pressure, "Pen width follows click pressure"),
    );
    ui.add(egui::Slider::new(&mut settings.smoothing, 0.0..=1.0).text("Smoothing"));

    heading(ui, "Appearance");
    choice(
        ui,
        &mut settings.theme,
        &[(Theme::System, "System"), (Theme::Light, "Light"), (Theme::Dark, "Dark")],
    );
    choice(
        ui,
        &mut settings.background,
        &[
            (Background::Blank, "Blank"),
            (Background::Dots, "Dots"),
            (Background::Grid, "Grid"),
            (Background::Lines, "Lines"),
        ],
    );

    heading(ui, "Draw on screen");
    let shown = settings.display.clone().unwrap_or_else(|| "All displays".into());
    egui::ComboBox::from_id_salt("display").selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(&mut settings.display, None, "All displays");
        for name in status.displays {
            ui.selectable_value(&mut settings.display, Some(name.clone()), name);
        }
    });

    heading(ui, "Global shortcuts");
    egui::Grid::new("hotkeys").num_columns(2).show(ui, |ui| {
        for (label, key) in [
            ("Trackpad as area", &mut settings.hotkeys.trackpad),
            ("Draw on screen", &mut settings.hotkeys.annotate),
            ("Draw or use apps", &mut settings.hotkeys.interact),
            ("Open canvas", &mut settings.hotkeys.canvas),
        ] {
            let label = ui.label(label);
            ui.add(egui::TextEdit::singleline(key).desired_width(120.0)).labelled_by(label.id);
            ui.end_row();
        }
    });
    if ui.button("Apply shortcuts").clicked() {
        commands.push(Command::ApplyHotkeys);
    }

    if can.speech {
        heading(ui, "Voice");
        let chosen = settings.voice_language.as_ref();
        let name = status.languages.iter().find(|(id, _)| Some(id) == chosen);
        let shown = name.map_or("System language", |(_, name)| name);
        egui::ComboBox::from_id_salt("voice").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut settings.voice_language, None, "System language");
            for (id, name) in status.languages {
                ui.selectable_value(&mut settings.voice_language, Some(id.clone()), name);
            }
        });
        ui.checkbox(&mut settings.voice_online, "Allow Apple's servers");
        ui.small(
            "Speech is recognized on this Mac when it knows the language. For other languages \
             macOS sends the sound to Apple, only while you dictate and only if you allow it.",
        );
    }

    heading(ui, "AI assistants");
    ui.small("Press I to ask from inside TRACK. It uses Claude Code with your own account.");
    ui.checkbox(&mut settings.assistants, "Let AI assistants draw");
    ui.small(
        "Apps on this computer that speak MCP can add, read, undo and clear your drawing. They \
         never see your screen through TRACK. What they read goes to the AI you use with them.",
    );
    if settings.assistants
        && let Ok(program) = std::env::current_exe()
    {
        let program = program.to_string_lossy();
        if ui.button("Copy command for Claude Code").clicked() {
            ui.ctx().copy_text(format!("claude mcp add --scope user track -- \"{program}\" mcp"));
        }
        if ui.button("Copy settings for other apps").clicked() {
            let server = serde_json::json!({ "command": program, "args": ["mcp"] });
            let config = serde_json::json!({ "mcpServers": { "track": server } });
            ui.ctx().copy_text(format!("{config:#}"));
        }
    }

    heading(ui, "This Mac");
    egui::Grid::new("capabilities").num_columns(2).show(ui, |ui| {
        for (name, available) in [
            ("Trackpad", can.trackpad),
            ("Click pressure", can.pressure),
            ("Finger positions", can.touch_positions),
            ("Space from other apps", can.keys_in_other_apps),
            ("Click-through overlay", can.click_through),
            ("Voice", can.speech),
            ("Reads handwriting", can.handwriting),
            ("Pen input to other apps", can.virtual_pen),
        ] {
            ui.label(name);
            ui.label(if available { "Available" } else { "Not available" });
            ui.end_row();
        }
    });
    if !can.virtual_pen {
        ui.small("Acting as a pen tablet in Photoshop or Krita needs a separate driver.");
    }

    heading(ui, "About");
    ui.label(concat!("TRACK ", env!("CARGO_PKG_VERSION"), ", created by izanmaizan"));
    ui.hyperlink_to("Source code and issues", env!("CARGO_PKG_REPOSITORY"));
}

fn choice<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) {
    ui.horizontal(|ui| {
        for (option, name) in options {
            let selected = value == option;
            let text = RichText::new(*name);
            let text = if selected { text.color(Color32::WHITE) } else { text };
            if ui.selectable_label(selected, text).clicked() {
                *value = *option;
            }
        }
    });
}

pub fn toolbar(
    ui: &mut Ui,
    settings: &mut Settings,
    drawing: bool,
    status: &Status,
    commands: &mut Vec<Command>,
) -> egui::Vec2 {
    let v = ui.visuals();
    let frame = Frame::new()
        .fill(v.panel_fill)
        .stroke(Stroke::new(1.0, v.text_color().gamma_multiply(0.25)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 6));
    let body = |ui: &mut Ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let grip = ui
                .add(
                    egui::Label::new(RichText::new(icon::DOTS_SIX_VERTICAL).size(20.0))
                        .selectable(false)
                        .sense(egui::Sense::drag()),
                )
                .on_hover_cursor(egui::CursorIcon::Grab);
            if let (true, Some(from), Some(to)) =
                ui.input(|i| (grip.dragged(), i.pointer.press_origin(), i.pointer.latest_pos()))
            {
                commands.push(Command::MoveToolbar(to - from));
            }
            let name = if drawing {
                "Drawing. Click to use the apps underneath"
            } else {
                "Using apps. Click to draw again"
            };
            let mode = if drawing { "Drawing" } else { "Using apps" };
            let text = RichText::new(format!("{}  {mode}", icon::HAND_POINTING));
            let text = if drawing { text.color(Color32::WHITE) } else { text };
            let button = egui::Button::new(text).min_size(vec2(104.0, 32.0)).corner_radius(6);
            let button = if drawing { button.fill(ACCENT) } else { button };
            if ui.add(button).on_hover_text(name).clicked() {
                commands.push(Command::ToggleInteraction);
            }
            ui.separator();
            ui.add_enabled_ui(drawing, |ui| {
                tool_buttons(ui, settings);
                voice_button(ui, status, commands);
                ask_button(ui, commands);
                ui.separator();
                swatches(ui, settings);
                size_slider(ui, settings);
            });
            ui.separator();
            history_buttons(ui, status, commands);
            for (name, format) in [("PNG", Format::Png), ("SVG", Format::Svg)] {
                if ui.button(name).on_hover_text("Save the annotations").clicked() {
                    commands.push(Command::Export(format));
                }
            }
            if icon_button(ui, icon::X, "Stop drawing on screen (Esc)", false).clicked() {
                commands.push(Command::ToggleAnnotation);
            }
        });
        if status.message.is_some() {
            ui.horizontal(|ui| message(ui, status, commands));
        }
    };
    frame.show(ui, body).response.rect.size()
}

pub fn finger_area(ui: &Ui, area: egui::Rect, settings: &Settings, hint: bool, note: Option<&str>) {
    crate::area::outline(ui, area, ACCENT);
    if !hint {
        return;
    }

    let id = egui::Id::unique("shortcut_sheet");
    let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let tab = !ui.ctx().egui_wants_keyboard_input()
        && ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab));

    if tab {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_temp(id, open));
    }

    let hint = if open {
        "Esc stop\nV select\nP pen\nH highlighter\nE eraser\nL line\nA arrow\nR rectangle\n\
         O ellipse\nT text\nM voice\nI ask AI\nF finger drawing\n1-6 colors\nCmd+Z undo\n\
         Cmd+Shift+Z redo\nCmd+F find\nCmd+E export\nCmd+0 reset zoom\nDelete selection\n\
         Cmd+Backspace clear\nTab hide keys"
    } else {
        "Esc stop\nP pen\nH highlighter\nE eraser\nM voice\nI ask AI\n1-6 colors\nCmd+Z undo\n\
         Tab all keys"
    };

    let display = if open { hint } else { note.unwrap_or(hint) };
    let (text, font) = (keys(display), FontId::proportional(14.0));
    let wrap = (area.width() - 60.0).clamp(80.0, 260.0);
    let text = ui.painter().layout(text, font, Color32::WHITE, wrap);
    let size = text.size() + vec2(48.0, 12.0);
    let min_y = area.top() + 12.0;
    let max_y = (area.bottom() - 12.0 - size.y).max(min_y);
    let y = if open { min_y } else { (area.center().y - size.y * 0.5).clamp(min_y, max_y) };
    let chip = egui::Rect::from_min_size(egui::pos2(area.left() + 12.0, y), size);

    ui.painter().rect_filled(chip, 6.0, Color32::from_black_alpha(170));
    let [r, g, b] = settings.brush().color;
    let dot = chip.left_top() + vec2(16.0, 15.0);
    ui.painter().circle(dot, 6.0, Color32::from_rgb(r, g, b), (1.0, Color32::WHITE));
    ui.painter().galley(chip.min + vec2(34.0, 6.0), text, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::Surface;

    #[test]
    fn tool_keys_still_work_after_tab() {
        let ctx = egui::Context::default();
        let (mut settings, mut surface) = (Settings::default(), Surface::default());
        for key in [None, Some(egui::Key::Tab), None, Some(egui::Key::L), None] {
            let events = key.map(|key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            let input =
                egui::RawInput { events: events.into_iter().collect(), ..Default::default() };
            let output = ctx.run_ui(input, |ui| {
                shortcuts(ui.ctx(), &mut settings, &mut Vec::new());
                surface.show(ui, &settings, false, None, None);
                finger_area(ui, ui.max_rect(), &settings, true, None);
            });
            output.drop_without_applying_deltas();
        }
        assert!(settings.tool == Tool::Shape(Shape::Line));
    }

    #[test]
    fn names_the_key_this_system_has() {
        let expected = if cfg!(target_os = "macos") { "Undo (Cmd+Z)" } else { "Undo (Ctrl+Z)" };
        assert_eq!(keys("Undo (Cmd+Z)"), expected);
    }
}
