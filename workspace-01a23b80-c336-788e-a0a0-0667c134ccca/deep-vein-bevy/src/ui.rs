use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{egui, EguiContexts};
use crate::model::*;
use crate::{UiMode, UiState, Toast};

fn color_res(r: ResKind) -> egui::Color32 {
    match r {
        ResKind::Iron => egui::Color32::from_rgb(184,201,210), ResKind::Copper => egui::Color32::from_rgb(228,147,104),
        ResKind::Coal => egui::Color32::from_rgb(138,147,158), ResKind::Crystal => egui::Color32::from_rgb(105,219,229),
        ResKind::Titanium => egui::Color32::from_rgb(180,169,232), ResKind::Steel => egui::Color32::from_rgb(220,228,230),
        ResKind::Circuits => egui::Color32::from_rgb(116,214,174), ResKind::Ammo => egui::Color32::from_rgb(232,181,110),
    }
}
fn cost_text(cost: &[(ResKind, f32)]) -> String {
    if cost.is_empty() { return "Бесплатно".into(); }
    cost.iter().map(|(r,n)| format!("{} {}", n, r.short())).collect::<Vec<_>>().join(" · ")
}
fn time_text(t: f32) -> String { format!("{:02}:{:02}", (t / 60.0) as u32, (t as u32) % 60) }
fn panel_frame() -> egui::Frame {
    egui::Frame::default().fill(egui::Color32::from_rgba_premultiplied(9, 13, 17, 250)).stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 48, 55))).inner_margin(egui::Margin::same(12.0))
}

pub fn ui_system(
    mut contexts: EguiContexts,
    mut game: ResMut<Game>,
    mut ui: ResMut<UiState>,
    time: Res<Time>,
    touch: Res<crate::touch::TouchState>,
) {
    let ctx = contexts.ctx_mut();
    if !ui.fonts_loaded {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("dejavu".into(), egui::FontData::from_static(include_bytes!("../assets/DejaVuSans.ttf")));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "dejavu".into());
        fonts.families.entry(egui::FontFamily::Monospace).or_default().insert(0, "dejavu".into());
        ctx.set_fonts(fonts);
        let mut style = (*ctx.style()).clone();
        style.visuals.dark_mode = true;
        style.visuals.override_text_color = Some(egui::Color32::from_rgb(211, 220, 223));
        style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(24, 32, 38);
        style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(44, 53, 58);
        style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(80, 61, 32);
        style.visuals.selection.bg_fill = egui::Color32::from_rgb(130, 88, 32);
        style.spacing.item_spacing = egui::vec2(7.0, 6.0);
        ctx.set_style(style);
        ui.fonts_loaded = true;
    }
    // Планшет: интерфейс под палец — крупнее, просторнее, без мелких целей.
    if touch.enabled && !ui.touch_style {
        let mut style = (*ctx.style()).clone();
        style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(17.0));
        style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(17.0));
        style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(13.5));
        style.text_styles.insert(egui::TextStyle::Monospace, egui::FontId::monospace(14.5));
        style.spacing.item_spacing = egui::vec2(10.0, 9.0);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
        style.spacing.interact_size.y = 42.0;
        ctx.set_style(style);
        ui.touch_style = true;
        ctx.request_repaint();
    }
    if !game.started {
        start_screen(ctx, &mut game);
        return;
    }
    top_bar(ctx, &mut game, &mut ui);
    // The right-hand panel claims its column first, so the build bar below only
    // spans the playable area and never scrolls underneath it.
    right_panel(ctx, &game);
    bottom_bar(ctx, &mut game, &mut ui);
    selection_panel(ctx, &mut game, &mut ui);
    if ui.show_tech { tech_window(ctx, &mut game, &mut ui); }
    if ui.show_help { help_window(ctx, &mut ui); }
    if game.status != GameStatus::Playing && !ui.end_dismissed { end_window(ctx, &mut game, &mut ui); }
    draw_toasts(ctx, &mut game, &mut ui, time.delta_seconds());
    touch_hints(ctx, touch.enabled);
    if debug_enabled() {
        debug_overlay(ctx, &ui, &ctx_dims());
    }
}

fn start_screen(ctx: &egui::Context, game: &mut Game) {
    let mut start = ctx.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter));
    egui::CentralPanel::default().frame(egui::Frame::default().fill(egui::Color32::from_rgb(6,9,12))).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(90.0);
            ui.label(egui::RichText::new("D E E P   V E I N   L O G I S T I C S").monospace().size(12.0).color(egui::Color32::from_rgb(121,136,143)));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("ГЛУБИННАЯ ЖИЛА").strong().size(64.0).color(egui::Color32::from_rgb(224,228,226)));
            ui.label(egui::RichText::new("RUST + BEVY // ЭКСПЕДИЦИЯ DVL–01").monospace().size(13.0).color(egui::Color32::from_rgb(244,166,42)));
            ui.add_space(24.0);
            ui.label(egui::RichText::new("Копай. Запитай. Соедини. Переживи смену.").size(19.0).color(egui::Color32::from_rgb(163,173,176)));
            ui.add_space(30.0);
            let b = egui::Button::new(egui::RichText::new("НОВАЯ ЭКСПЕДИЦИЯ   →").strong().size(18.0).color(egui::Color32::from_rgb(20,16,9)))
                .fill(egui::Color32::from_rgb(244,166,42)).min_size(egui::vec2(300.0, 54.0));
            let mut button_clicked = false;
            if ui.add(b).clicked() { button_clicked = true; }
            if button_clicked { start = true; }
            ui.add_space(18.0);
            ui.label(egui::RichText::new("B — бурение   ·   C — конвейер   ·   V — ЛЭП   ·   T — технологии   ·   F1 — управление").monospace().size(11.0).color(egui::Color32::from_rgb(90,105,112)));
            ui.add_space(55.0);
            ui.separator();
            ui.label(egui::RichText::new("НАУШНИКИ НЕ ТРЕБУЮТСЯ // СЕКТОР: 96×72 // ПРОЦЕДУРНАЯ ПОРОДА").monospace().size(10.0).color(egui::Color32::from_rgb(59,73,80)));
        });
        // Any click or Space/Enter launches the expedition — the title screen must
        // never depend on exactly where a button landed.
        let anywhere = ui.interact(ui.max_rect(), egui::Id::new("start_anywhere"), egui::Sense::click());
        if anywhere.clicked() { start = true; }
    });
    if start { game.started = true; }
}

fn top_bar(ctx: &egui::Context, game: &mut Game, ui_state: &mut UiState) {
    let width = ctx.screen_rect().width();
    egui::TopBottomPanel::top("top_bar").frame(panel_frame()).show(ctx, |ui| {
        ui.horizontal(|ui| {
            // Узкий экран (планшет в портрете, окно половины монитора):
            // логотип и часть ресурсов уступают место управлению симуляцией.
            if width >= 1100.0 {
                ui.label(egui::RichText::new("DEEP VEIN").strong().size(18.0).color(egui::Color32::from_rgb(244,166,42)));
                ui.separator();
            }
            // На планшете весь список из восьми ресурсов не помещается и
            // наезжает на таймер — оставляем те, что нужны каждую минуту.
            let shown: &[ResKind] = if width >= 1500.0 {
                &ALL_RES
            } else if width >= 980.0 {
                &[ResKind::Iron, ResKind::Copper, ResKind::Coal, ResKind::Ammo]
            } else {
                &[ResKind::Iron, ResKind::Copper, ResKind::Coal]
            };
            for r in ALL_RES {
                if !shown.contains(&r) { continue; }
                ui.label(egui::RichText::new(format!("{} {}", r.short(), game.stock.get(r).floor() as i32)).monospace().size(12.0).color(color_res(r)))
                    .on_hover_text(r.name());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("F1").on_hover_text("Управление").clicked() { ui_state.show_help = !ui_state.show_help; }
                if ui.button("T").on_hover_text("Технологии").clicked() { ui_state.show_tech = !ui_state.show_tech; }
                for speed in [3.0, 2.0, 1.0] {
                    if ui.selectable_label(game.speed == speed, format!("{}×", speed as i32)).clicked() { game.speed = speed; }
                }
                if ui.button(if game.paused { "▶" } else { "❚❚" }).clicked() { game.paused = !game.paused; }
                ui.label(egui::RichText::new(time_text(game.time)).monospace().size(14.0));
                ui.separator();
                ui.label(egui::RichText::new(format!("⚡ {:.0}/{:.0} кВт", game.power_gen, game.power_demand)).monospace().size(12.0).color(if game.power_satisfaction < 0.95 { egui::Color32::from_rgb(240,90,75) } else { egui::Color32::from_rgb(121,200,147) }));
            });
        });
    });
}

fn bottom_bar(ctx: &egui::Context, game: &mut Game, ui_state: &mut UiState) {
    egui::TopBottomPanel::bottom("build_bar").frame(panel_frame()).show(ctx, |ui| {
        let action = |ui: &mut egui::Ui, text: &str, selected: bool| {
            let label = egui::RichText::new(text).size(12.5);
            ui.add(egui::Button::new(label).min_size(egui::vec2(0.0, 29.0))
                .fill(if selected { egui::Color32::from_rgb(96, 70, 28) } else { egui::Color32::from_rgb(22, 28, 33) })
                .stroke(egui::Stroke::new(1.0, if selected { egui::Color32::from_rgb(244, 166, 42) } else { egui::Color32::from_rgb(44, 54, 60) }))).clicked()
        };
        ui.horizontal(|ui| {
            if action(ui, "⛏ Бурить", ui_state.mode == UiMode::Mine) { ui_state.mode = UiMode::Mine; ui_state.link_sources.clear(); }
            if action(ui, "⇄ Линия", ui_state.mode == UiMode::Link) { ui_state.mode = UiMode::Link; ui_state.link_sources.clear(); }
            ui.separator();
            egui::ScrollArea::horizontal().id_source("build_strip").auto_shrink([false, true]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for kind in BUILD_ORDER {
                        let def = kind.def();
                        let unlocked = game.unlocked(kind);
                        let short = def.name.replace("Угольный ", "").replace("Исслед. ", "").replace("Оптико-электронный ", "Электронный ");
                        let short = if short.chars().count() > 12 { format!("{}…", short.chars().take(11).collect::<String>()) } else { short };
                        let label = format!("{} {}", def.hotkey, short);
                        let response = ui.add_enabled(unlocked, egui::SelectableLabel::new(ui_state.mode == UiMode::Build(kind), label));
                        if response.clicked() { ui_state.mode = UiMode::Build(kind); ui_state.link_sources.clear(); }
                        response.on_hover_ui(|ui| {
                            ui.label(egui::RichText::new(def.name).strong());
                            ui.label(def.desc);
                            if !def.recipe.is_empty() { ui.label(def.recipe); }
                            ui.label(format!("{} · {} кВт", cost_text(def.cost), def.power));
                            if let Some(req) = def.requires { ui.label(format!("Требуется: {}", req.name())); }
                        });
                    }
                    ui.separator();
                    if action(ui, "G · Шагоход", false) { let _ = game.produce_unit(false); }
                    if action(ui, "X · Снос", ui_state.mode == UiMode::Bulldoze) { ui_state.mode = UiMode::Bulldoze; }
                });
            });
        });
        ui.horizontal(|ui| {
            let touch = ui_state.touch_style;
            let hint = match (touch, &ui_state.mode) {
                (true, UiMode::Select) => "ТАП — выбор · УДЕРЖАНИЕ — приказ · 2 ПАЛЬЦА — панорама · ЩИПОК — масштаб",
                (true, UiMode::Mine) => "ПРОВЕДИТЕ ПАЛЬЦЕМ по породе — назначить бурение",
                (true, UiMode::Link) => "ОБВЕДИТЕ ПАЛЬЦЕМ автобуры и цехи",
                (true, UiMode::LinkTarget) => "ТАП по Ядру или цеху-приёмнику · УДЕРЖАНИЕ — отмена",
                (true, UiMode::Build(_)) => "ТАП — разместить · УДЕРЖАНИЕ — демонтаж",
                (true, UiMode::Bulldoze) => "ТАП по модулю — снос с возвратом 50%",
                (false, _) => match ui_state.mode {
                UiMode::Select => "ЛКМ — выбор · ПКМ — приказ / отмена · WASD — камера · колесо — масштаб",
                UiMode::Mine => "Протяните ЛКМ по освещённой породе. Гранит требует «Алмазные коронки».",
                UiMode::Link => "Выделите рамкой автобуры/цехи, затем кликните по зданию-приёмнику.",
                UiMode::LinkTarget => "Кликните по Ядру, складу или производственному цеху.",
                UiMode::Build(kind) => kind.def().desc,
                UiMode::Bulldoze => "Клик по модулю — демонтаж с возвратом 50% ресурсов.",
                },
            };
            ui.label(egui::RichText::new(hint).monospace().size(if touch { 12.0 } else { 10.0 }).color(egui::Color32::from_rgb(160,141,105)));
            let _ = &touch;
        });
    });
}

fn right_panel(ctx: &egui::Context, game: &Game) {
    egui::SidePanel::right("directives").exact_width(264.0).resizable(false).frame(panel_frame()).show(ctx, |ui| {
        ui.label(egui::RichText::new("ДИРЕКТИВЫ").monospace().size(11.0).color(egui::Color32::from_rgb(244,166,42)));
        ui.separator();
        let steps = ["Постройте автобур на жиле", "Соедините автобур с Ядром [C]", "Установите прожектор", "Постройте плавильню", "Завершите исследование [T]", "Создайте шагоход [G]", "Найдите и уничтожьте вражеское Ядро"];
        let current = game.objective_step();
        for (i, step) in steps.iter().enumerate() {
            let done = i < current;
            let marker = if done { "✓" } else if i == current { "◆" } else { "○" };
            let color = if done { egui::Color32::from_rgb(90,125,100) } else if i == current { egui::Color32::from_rgb(229,202,151) } else { egui::Color32::from_rgb(86,101,108) };
            ui.label(egui::RichText::new(format!("{} {}", marker, step)).size(11.0).color(color));
        }
        ui.add_space(10.0);
        ui.separator();
        ui.label(egui::RichText::new("ЖУРНАЛ СМЕНЫ").monospace().size(10.0).color(egui::Color32::from_rgb(100,116,124)));
        for event in game.events.iter().take(6) {
            let color = match event.kind { MsgKind::Danger => egui::Color32::from_rgb(232,111,95), MsgKind::Warning => egui::Color32::from_rgb(222,170,90), MsgKind::Success => egui::Color32::from_rgb(126,190,143), _ => egui::Color32::from_rgb(140,154,160) };
            ui.label(egui::RichText::new(format!("{}  {}", time_text(event.time), event.text)).size(9.0).color(color));
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new(format!("ВОЛНА {} · ПРОТИВНИКОВ {}", game.ai_wave, game.enemies.len())).monospace().size(10.0).color(egui::Color32::from_rgb(182,99,83)));
    });
}

fn selection_panel(ctx: &egui::Context, game: &mut Game, ui_state: &mut UiState) {
    let selected_units: Vec<PlayerUnit> = game.units.iter().filter(|u| u.selected).cloned().collect();
    let building = game.selected_building.and_then(|id| game.building(id).cloned());
    if selected_units.is_empty() && building.is_none() { return; }
    egui::SidePanel::left("selection").exact_width(272.0).resizable(false).frame(panel_frame()).show(ctx, |ui| {
        if let Some(u) = selected_units.first() {
            ui.label(egui::RichText::new(if selected_units.len() > 1 { format!("ОТРЯД · {} ЮНИТОВ", selected_units.len()) } else if u.kind == 1 { "МЕХ «БАСТИОН»".to_string() } else { "ШАГОХОД «СТРАННИК»".to_string() }).strong().size(17.0));
            ui.label(format!("Целостность: {:.0}/{:.0}", u.hp, u.max_hp));
            ui.add(egui::ProgressBar::new((u.hp/u.max_hp).clamp(0.0,1.0)).desired_width(210.0));
            let mul = if game.has_tech(Tech::War4) { 1.75 } else { 1.0 } * if game.has_tech(Tech::War3) { 1.25 } else { 1.0 };
            ui.label(format!("Урон: {:.0} · Дальность: {:.1}", u.damage * mul, u.range));
            ui.label(format!("Фары: {}", if u.lights_off { "выключены" } else { "активны" }));
            if ui.button("Фары F").clicked() { for unit in game.units.iter_mut().filter(|v| v.selected) { unit.lights_off = !unit.lights_off; } }
            ui.label(egui::RichText::new("ПКМ по земле — движение
ПКМ по противнику — атака").size(10.0).color(egui::Color32::from_rgb(115,133,140)));
        } else if let Some(b) = building {
            let def = b.kind.def();
            ui.label(egui::RichText::new(def.name).strong().size(17.0));
            ui.label(format!("HP {:.0}/{:.0} · {}", b.hp, b.max_hp, if b.tripped { "АВАРИЯ" } else if !b.enabled { "ОТКЛЮЧЁН" } else if b.powered { "ЗАПИТАН" } else { "НЕТ ПИТАНИЯ" }));
            if def.power > 0.0 { ui.label(format!("Нагрузка: {:.0} кВт · сеть {:.0}%", def.power, b.power_factor * 100.0)); }
            if !def.recipe.is_empty() { ui.label(def.recipe); }
            ui.label("Вход:");
            ui.horizontal_wrapped(|ui| { for r in ALL_RES { if b.input[r.index()] > 0.01 { ui.label(format!("{} {:.0}", r.short(), b.input[r.index()])); } } });
            if !def.outputs.is_empty() {
                ui.label("Выход:");
                ui.horizontal_wrapped(|ui| { for r in ALL_RES { if b.output[r.index()] > 0.01 { ui.label(format!("{} {:.0}", r.short(), b.output[r.index()])); } } });
            }
            ui.horizontal_wrapped(|ui| {
                let big = |ui: &mut egui::Ui, text: &str| ui.add(egui::Button::new(text).min_size(egui::vec2(0.0, if ui_state.touch_style { 44.0 } else { 24.0 }))).clicked();
                if b.kind == BKind::Core {
                    if big(ui, "Странник") { let _ = game.produce_unit(false); }
                    if big(ui, "Бастион") { let _ = game.produce_unit(true); }
                }
                if b.kind == BKind::Research && ui.button("Терминал").clicked() { ui_state.show_tech = true; }
                if !def.outputs.is_empty() && ui.button("Линия C").clicked() { ui_state.link_sources = vec![b.id]; ui_state.mode = UiMode::LinkTarget; }
                if b.kind != BKind::Core && ui.button(if b.enabled { "Отключить" } else { "Включить" }).clicked() { if let Some(bb) = game.building_mut(b.id) { bb.enabled = !bb.enabled; } game.recompute_power(); }
                if b.tripped && ui.button("Сброс защиты").clicked() { if let Some(bb) = game.building_mut(b.id) { bb.tripped = false; } game.recompute_power(); }
            });
        }
    });
}

fn tech_window(ctx: &egui::Context, game: &mut Game, ui_state: &mut UiState) {
    let mut close = false;
    egui::Window::new("ИССЛЕДОВАТЕЛЬСКИЙ ТЕРМИНАЛ").default_width(850.0).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if let Some(r) = &game.research { ui.label(format!("{}: {:.0}/{:.0} с", r.tech.name(), r.progress, r.tech.time())); ui.add(egui::ProgressBar::new(r.progress/r.tech.time()).desired_width(240.0)); }
            else { ui.label("Терминал ожидает директиву."); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.button("×").clicked() { close = true; } });
        });
        ui.separator();
        ui.columns(3, |columns| {
            for (branch, name) in [(0, "ГОРНОЕ ДЕЛО"), (1, "ЭНЕРГЕТИКА"), (2, "ПОДЗЕМНАЯ ВОЙНА")] {
                let ui = &mut columns[branch];
                ui.label(egui::RichText::new(name).strong().color(egui::Color32::from_rgb(244,166,42)));
                for tech in ALL_TECHS.iter().filter(|t| t.branch() == branch) {
                    let done = game.has_tech(*tech);
                    let current = game.research.as_ref().map(|r| r.tech == *tech).unwrap_or(false);
                    let prereq = tech.requires().map(|r| game.has_tech(r)).unwrap_or(true);
                    egui::Frame::default().stroke(egui::Stroke::new(1.0, if current { egui::Color32::from_rgb(244,166,42) } else if done { egui::Color32::from_rgb(70,120,85) } else { egui::Color32::from_rgb(50,60,65) })).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
                        ui.label(egui::RichText::new(tech.name()).strong());
                        ui.label(egui::RichText::new(tech.desc()).size(10.0).color(egui::Color32::from_rgb(137,150,155)));
                        ui.label(egui::RichText::new(format!("{} · {:.0} с", cost_text(tech.cost()), tech.time())).monospace().size(9.0));
                        if done { ui.label(egui::RichText::new("ОТКРЫТО").color(egui::Color32::from_rgb(121,200,147))); }
                        else if ui.add_enabled(!current && prereq && game.research.is_none(), egui::Button::new(if current { "В ПРОЦЕССЕ" } else { "ИССЛЕДОВАТЬ" })).clicked() {
                            if let Err(e) = game.start_research(*tech) { ui_state.push_toast("ИССЛЕДОВАНИЕ", &e); }
                        }
                        if !prereq { ui.label(egui::RichText::new("Нужен предыдущий уровень").size(9.0).color(egui::Color32::from_rgb(130,85,75))); }
                    });
                    ui.add_space(5.0);
                }
            }
        });
    });
    if close { ui_state.show_tech = false; }
}

fn help_window(ctx: &egui::Context, ui_state: &mut UiState) {
    egui::Window::new("ПОЛЕВОЙ УСТАВ").default_width(520.0).collapsible(false).show(ctx, |ui| {
        egui::Grid::new("help_grid").num_columns(2).spacing([20.0,8.0]).show(ui, |ui| {
            for (key, text) in [
                ("WASD / стрелки", "Камера"), ("Колесо", "Масштаб"), ("B + drag", "Разметка бурения"),
                ("C + drag", "Источники конвейера"), ("V", "Опора ЛЭП"), ("1—0", "Быстрый выбор построек"),
                ("G", "Создать шагоход"), ("ЛКМ", "Выбор / строительство"), ("ПКМ", "Приказ / отмена"),
                ("Q", "Копировать здание"), ("X", "Демонтаж"), ("T", "Технологии"),
                ("F", "Фары юнитов"), ("Space", "Пауза"), ("Home", "Камера к Ядру"), ("F1", "Помощь"),
            ] { ui.label(egui::RichText::new(key).monospace().color(egui::Color32::from_rgb(244,166,42))); ui.label(text); ui.end_row(); }
        });
        ui.separator();
        ui.label("Турели видят только освещённые цели. Провода имеют дальность и нагрузку. Гранит требует исследование. Конвейеры строятся по открытым проходам.");
        if ui.button("Закрыть").clicked() { ui_state.show_help = false; }
    });
}

fn end_window(ctx: &egui::Context, game: &mut Game, ui_state: &mut UiState) {
    let won = game.status == GameStatus::Won;
    egui::Window::new(if won { "ЖИЛА ПОКОРЕНА" } else { "СВЯЗЬ ПОТЕРЯНА" }).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0,0.0]).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(if won { "ВРАЖЕСКОЕ ЯДРО УНИЧТОЖЕНО" } else { "НАШЕ ЯДРО ПОТЕРЯНО" }).strong().size(24.0).color(if won { egui::Color32::from_rgb(244,186,80) } else { egui::Color32::from_rgb(240,90,75) }));
            ui.add_space(10.0);
            ui.label(format!("Время: {} · Породы: {} · Целей: {}", time_text(game.time), game.stats_mined, game.stats_kills));
            if ui.button("Продолжить наблюдение").clicked() { ui_state.end_dismissed = true; game.paused = true; }
        });
    });
}

/// True when the cursor sits over any HUD surface, including widgets that live
/// inside horizontal scroll areas (egui's own hover test misses those because the
/// inner `ui` extends past the panel clip rect).
pub fn pointer_on_ui(ctx: &egui::Context, window: &Window) -> bool {
    if ctx.is_pointer_over_area() || ctx.wants_pointer_input() { return true; }
    let Some(cursor) = window.cursor_position() else { return false };
    let scale = window.scale_factor().max(0.001);
    pointer_on_ui_points(ctx, cursor / scale)
}

/// То же, но для точки, уже выраженной в координатах egui (так приходит палец).
pub fn pointer_on_ui_points(ctx: &egui::Context, points: Vec2) -> bool {
    let p = egui::pos2(points.x, points.y);
    let mut hit = false;
    for id in [egui::Id::new("directives"), egui::Id::new("selection"), egui::Id::new("build_bar"), egui::Id::new("top_bar")] {
        if let Some(rect) = ctx.memory(|m| m.area_rect(id)) { if rect.contains(p) { hit = true; } }
    }
    hit
}

fn draw_toasts(ctx: &egui::Context, game: &mut Game, ui_state: &mut UiState, dt: f32) {
    let messages: Vec<GameMsg> = game.messages.drain(..).collect();
    for m in messages { ui_state.toasts.push(Toast { title: m.title, text: m.text, kind: m.kind, life: 4.5 }); }
    for toast in &mut ui_state.toasts { toast.life -= dt; }
    ui_state.toasts.retain(|t| t.life > 0.0);
    for (i, toast) in ui_state.toasts.iter().enumerate().take(5) {
        let color = match toast.kind { MsgKind::Danger => egui::Color32::from_rgb(240,90,75), MsgKind::Warning => egui::Color32::from_rgb(244,166,42), MsgKind::Success => egui::Color32::from_rgb(121,200,147), _ => egui::Color32::from_rgb(105,190,200) };
        egui::Area::new(egui::Id::new(("toast", i))).anchor(egui::Align2::RIGHT_TOP, [-18.0, ctx.screen_rect().height() - 150.0 - i as f32 * 72.0]).show(ctx, |ui| {
            egui::Frame::default().fill(egui::Color32::from_rgba_premultiplied(12,17,21,245)).stroke(egui::Stroke::new(1.0, color)).inner_margin(egui::Margin::same(10.0)).show(ui, |ui| {
                ui.set_width(275.0);
                ui.label(egui::RichText::new(&toast.title).strong().color(color));
                ui.label(egui::RichText::new(&toast.text).size(10.0));
            });
        });
    }
}

/// Включается через `?debug=1`: показывает, как согласованы окно, egui и касания.
static DEBUG_UI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
fn debug_enabled() -> bool { *DEBUG_UI.get_or_init(|| crate::css::url_flag("debug")) }

struct Dims { win: Vec2, dpr: f32, ppp: f32, screen: egui::Vec2, pointer: Option<egui::Pos2>, zoom: f32 }

fn ctx_dims() -> Dims {
    Dims { win: Vec2::ZERO, dpr: 0.0, ppp: 0.0, screen: egui::vec2(0.0, 0.0), pointer: None, zoom: 0.0 }
}

fn debug_overlay(ctx: &egui::Context, ui_state: &UiState, _d: &Dims) {
    let ptr = ctx.input(|i| i.pointer.latest_pos());
    let text = format!(
        "окно(буфер?): см. лог\nscale_factor egui: {:.3}\nppp: {:.3}\nscreen_rect: {:.0}x{:.0}\nzoom: {:.2}\npointer: {}\ntouch: {}\ncanvas: {}",
        ctx.pixels_per_point(),
        ctx.pixels_per_point(),
        ctx.screen_rect().width(),
        ctx.screen_rect().height(),
        ui_state.zoom,
        ptr.map(|p| format!("{:.0},{:.0}", p.x, p.y)).unwrap_or_else(|| "нет".into()),
        ui_state.touch_style,
        crate::css::canvas_size_text(),
    );
    egui::Area::new(egui::Id::new("debug_ui"))
        .anchor(egui::Align2::LEFT_BOTTOM, [8.0, -140.0])
        // Панель только для чтения: не перехватывает тапы и клики.
        .interactable(false)
        .show(ctx, |ui| {
        egui::Frame::default().fill(egui::Color32::from_rgba_premultiplied(0,0,0,220)).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
            ui.label(egui::RichText::new(text).monospace().size(12.0).color(egui::Color32::from_rgb(120,220,140)));
        });
    });
}

/// Подсказки для планшета: жесты вместо клавиш и просьба повернуть экран.
fn touch_hints(ctx: &egui::Context, touch: bool) {
    if !touch { return; }
    // Портретный экран: игра задумана широкой, честно говорим об этом.
    let screen = ctx.screen_rect();
    if screen.height() > screen.width() * 1.05 {
        egui::Area::new(egui::Id::new("rotate_hint"))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .order(egui::Order::Foreground)
            // Подсказка не перехватывает тапы: игра остаётся играбельной и в портрете.
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::default()
                    .fill(egui::Color32::from_rgba_premultiplied(8, 12, 16, 246))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(244, 166, 42)))
                    .inner_margin(egui::Margin::same(22.0))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new("ПОВЕРНИТЕ ПЛАНШЕТ").strong().size(24.0).color(egui::Color32::from_rgb(244, 166, 42)));
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new("Игра рассчитана на альбомную ориентацию:\nпанели стройки и директив не помещаются в портрет.").size(15.0));
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new("↻  горизонтально").monospace().size(12.0).color(egui::Color32::from_rgb(120, 135, 142)));
                        });
                    });
            });
    }
}
