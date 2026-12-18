use crate::language::Language;
use crate::{
    app::App,
    dependencies::{self, NAMES},
    models::Options,
    timecode,
};
use eframe::egui::*;
use std::{path::Path, sync::atomic::Ordering};
const WHITE: Color32 = Color32::WHITE;
const BG: Color32 = Color32::from_gray(9);
pub fn style(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.extreme_bg_color = BG;
    v.window_fill = Color32::from_gray(20);
    v.faint_bg_color = Color32::from_gray(24);
    v.selection.bg_fill = Color32::from_gray(62);
    v.selection.stroke = Stroke::new(1_f32, WHITE);
    v.hyperlink_color = WHITE;
    v.warn_fg_color = WHITE;
    v.error_fg_color = WHITE;
    for (w, shade) in [
        (&mut v.widgets.noninteractive, 22),
        (&mut v.widgets.inactive, 32),
        (&mut v.widgets.hovered, 48),
        (&mut v.widgets.active, 62),
        (&mut v.widgets.open, 52),
    ] {
        w.bg_fill = Color32::from_gray(shade);
        w.weak_bg_fill = w.bg_fill;
        w.bg_stroke = Stroke::new(1_f32, Color32::from_gray(if shade > 32 { 100 } else { 52 }));
        w.fg_stroke = Stroke::new(1.5_f32, WHITE);
        w.corner_radius = CornerRadius::same(6);
    }
    ctx.set_theme(ThemePreference::Dark);
    v.override_text_color = Some(WHITE);
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.interact_size.y = 30.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
    });
}
fn card() -> Frame {
    Frame::new()
        .fill(Color32::from_gray(18))
        .stroke(Stroke::new(1_f32, Color32::from_gray(44)))
        .corner_radius(13)
        .inner_margin(15)
}
fn choose<T: PartialEq + Clone + ToString>(
    lang: Language,
    ui: &mut Ui,
    id: &str,
    value: &mut T,
    choices: &[T],
) {
    let label = |v: &T| match id {
        "Высота" if v.to_string() == "0" => lang.pick("Макс.", "Best").into(),
        "Высота" => format!("{}p", v.to_string()),
        "Битрейт" => format!("{} {}", v.to_string(), lang.pick("кбит/с", "kbps")),
        _ => lang.message(&v.to_string()),
    };
    ComboBox::from_id_salt(id)
        .selected_text(label(value))
        .show_ui(ui, |ui| {
            for v in choices {
                ui.selectable_value(value, v.clone(), label(v));
            }
        });
}
fn select(lang: Language, ui: &mut Ui, id: &str, v: &mut String, items: &[&str]) {
    choose(
        lang,
        ui,
        id,
        v,
        &items.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
    )
}
pub fn format_controls(lang: Language, ui: &mut Ui, o: &mut Options) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(!o.audio, lang.pick("Видео", "Video"))
            .clicked()
        {
            o.audio = false;
            o.premiere = false
        }
        if ui
            .selectable_value(&mut o.audio, true, lang.pick("Аудио", "Audio"))
            .clicked()
        {
            o.premiere = false;
        }
    });
    if o.preset() {
        o.video = "MP4".into();
        o.height = 1080;
        o.codec = "H.264".into();
    }
    ui.horizontal_wrapped(|ui| {
        if o.audio {
            select(
                lang,
                ui,
                lang.pick("Аудио", "Audio"),
                &mut o.music,
                &["MP3", "WAV", "M4A"],
            );
            if o.music != "WAV" {
                choose(lang, ui, "Битрейт", &mut o.rate, &[128, 192, 256, 320]);
            }
        } else {
            select(
                lang,
                ui,
                lang.pick("Видео", "Video"),
                &mut o.video,
                &["MP4", "MKV", "WebM"],
            );
            choose(
                lang,
                ui,
                "Высота",
                &mut o.height,
                &[360, 480, 720, 1080, 1440, 2160, 0],
            );
            select(
                lang,
                ui,
                "Кодек",
                &mut o.codec,
                &["Авто", "H.264", "H.265", "VP9", "AV1"],
            );
        }
    });
    if o.preset() {
        if o.video != "MP4" || o.height != 1080 || o.codec != "H.264" {
            o.premiere = false;
        } else {
            ui.label(lang.pick(
                "AAC · Без перекодирования при наличии совместимых потоков",
                "AAC · Compatible streams are saved without re-encoding",
            ));
        }
    }
}
fn controls(lang: Language, ui: &mut Ui, o: &mut Options, d: Option<f64>) {
    ui.separator();
    ui.checkbox(&mut o.clip, lang.pick("Скачать фрагмент", "Download clip"));
    if o.clip {
        ui.horizontal_wrapped(|ui| {
            for (name, t) in [
                (lang.pick("Начало", "Start"), &mut o.start),
                (lang.pick("Конец", "End"), &mut o.end),
            ] {
                ui.label(name);
                ui.add(
                    TextEdit::singleline(t)
                        .desired_width(85.)
                        .font(TextStyle::Monospace),
                );
            }
            match timecode::range(&o.start, &o.end, d) {
                Ok(t) => ui.colored_label(WHITE, timecode::show(t)),
                Err(e) => ui.colored_label(WHITE, lang.message(&e)),
            };
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut o.accurate, false, lang.pick("Быстро", "Fast"));
            ui.selectable_value(&mut o.accurate, true, lang.pick("Точно", "Accurate"));
            ui.label(if o.accurate {
                lang.pick(
                    "Перекодирование займёт больше времени",
                    "Re-encoding takes extra time",
                )
            } else {
                lang.pick(
                    "Возможен сдвиг до ключевого кадра",
                    "Cuts may shift to a nearby keyframe",
                )
            });
        });
    }
    ui.horizontal(|ui| {
        if ui.button(lang.pick("Папка…", "Folder…")).clicked()
            && let Some(p) = rfd::FileDialog::new()
                .set_directory(&o.folder)
                .pick_folder()
        {
            o.folder = p
        }
        ui.add(Label::new(o.folder.display().to_string()).truncate())
            .on_hover_text(o.folder.display().to_string());
    });
}
fn open(lang: Language, ui: &mut Ui, path: &Path) {
    if ui.small_button(lang.pick("Открыть", "Open")).clicked() {
        dependencies::open(path)
    }
    if ui
        .small_button(lang.pick("В папку", "Show folder"))
        .clicked()
        && let Some(dir) = path.parent()
    {
        dependencies::open(dir)
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        let lang = Language(self.cfg.english);
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(20))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.heading("Media Downloader");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.toggle_value(
                                    &mut self.settings,
                                    lang.pick("Настройки", "Settings"),
                                );
                                let changed = ui
                                    .selectable_value(&mut self.cfg.english, true, "EN")
                                    .changed();
                                if ui
                                    .selectable_value(&mut self.cfg.english, false, "RU")
                                    .changed()
                                    || changed
                                {
                                    self.save_settings();
                                    ctx.request_repaint();
                                }
                            });
                        });
                        if self.settings {
                            card().show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(lang.pick("Сегменты", "Segments"));
                                    ui.add(
                                        DragValue::new(&mut self.cfg.options.segments)
                                            .range(1..=32),
                                    );
                                    ui.label("H.264");
                                    select(
                                        lang,
                                        ui,
                                        "GPU",
                                        &mut self.cfg.options.hw,
                                        &["Авто", "NVIDIA", "Intel", "AMD", "CPU"],
                                    );
                                });
                                for (i, name) in NAMES.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if ui.button(format!("{name}…")).clicked()
                                            && let Some(p) = rfd::FileDialog::new()
                                                .add_filter(
                                                    lang.pick("Программа", "Executable"),
                                                    &["exe"],
                                                )
                                                .pick_file()
                                        {
                                            self.cfg.options.paths[i] = p;
                                            self.tools =
                                                dependencies::tools(&self.cfg.options.paths);
                                        }
                                        if let Some(p) = &self.tools[i] {
                                            ui.add(Label::new(p.display().to_string()).truncate())
                                                .on_hover_text(p.display().to_string());
                                        } else {
                                            ui.colored_label(
                                                WHITE,
                                                lang.pick("Не найдено", "Missing"),
                                            );
                                        }
                                    });
                                }
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add_enabled(
                                            self.pending.is_none()
                                                && !self.jobs.iter().any(|j| j.active),
                                            Button::new(
                                                lang.pick("Обновить yt-dlp", "Update yt-dlp"),
                                            ),
                                        )
                                        .clicked()
                                    {
                                        self.inspect(true)
                                    }
                                    if ui.button(lang.pick("Сохранить", "Save")).clicked()
                                    {
                                        self.save_settings();
                                        self.settings = false;
                                    }
                                });
                            });
                        }
                        card().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(
                                    TextEdit::singleline(&mut self.cfg.options.url)
                                        .hint_text(lang.pick(
                                            "Ссылка на YouTube, Instagram или TikTok",
                                            "YouTube, Instagram or TikTok URL",
                                        ))
                                        .desired_width((ui.available_width() - 220.).max(150.)),
                                );
                                if ui.button(lang.pick("Вставить", "Paste")).clicked() {
                                    match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                                        Ok(s) => self.cfg.options.url = s.trim().into(),
                                        Err(e) => self.note = e.to_string(),
                                    }
                                }
                                if self.pending.is_some() {
                                    ui.spinner();
                                } else if ui.button(lang.pick("Сведения", "Details")).clicked()
                                {
                                    self.inspect(false)
                                }
                            });
                            let current = self
                                .preview
                                .as_ref()
                                .filter(|p| p.0 == self.cfg.options.url);
                            if let Some((_, m, image)) = current {
                                ui.horizontal(|ui| {
                                    if let Some(t) = image {
                                        ui.add(Image::new(t).max_size(vec2(155., 95.)));
                                    }
                                    ui.vertical(|ui| {
                                        ui.strong(&m.title);
                                        ui.label(lang.message(&m.details));
                                    });
                                });
                            }
                            let duration = current.and_then(|p| p.1.duration);
                            format_controls(lang, ui, &mut self.cfg.options);
                            if crate::presets::show(
                                ui,
                                lang,
                                &mut self.cfg.options,
                                &mut self.cfg.presets,
                                &mut self.editor,
                            ) {
                                self.save_settings();
                                ctx.request_repaint();
                            }
                            controls(lang, ui, &mut self.cfg.options, duration);
                            if ui
                                .add_sized(
                                    [ui.available_width(), 40.],
                                    Button::new(
                                        RichText::new(lang.pick("Скачать", "Download"))
                                            .strong()
                                            .color(BG),
                                    )
                                    .fill(WHITE)
                                    .corner_radius(9),
                                )
                                .clicked()
                            {
                                self.cfg.options.url =
                                    crate::models::Source::normalized(&self.cfg.options.url);
                                self.enqueue(self.cfg.options.clone());
                            }
                            if !self.note.is_empty() {
                                ui.colored_label(WHITE, lang.message(&self.note));
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.strong(format!(
                                "{}  ·  {}",
                                lang.pick("Очередь", "Queue"),
                                self.jobs.iter().filter(|j| j.active).count()
                            ));
                            if !self.jobs.is_empty()
                                && ui
                                    .small_button(lang.pick("Убрать завершённые", "Clear finished"))
                                    .clicked()
                            {
                                self.jobs.retain(|j| j.active)
                            }
                        });
                        if self.jobs.is_empty() {
                            ui.label(lang.pick(
                                "Здесь появятся ваши загрузки",
                                "Your downloads will appear here",
                            ));
                        }
                        let mut retry = None;
                        for (id, j) in self.jobs.iter_mut().enumerate() {
                            ui.push_id(id, |ui| {
                                card().show(ui, |ui| {
                                    ui.strong(&j.title);
                                    ui.label(lang.message(&j.options.summary()));
                                    ui.horizontal_wrapped(|ui| {
                                        if j.active && j.progress.is_none() {
                                            ui.spinner();
                                        }
                                        ui.label(lang.message(&j.state));
                                    });
                                    if let Some(p) = j.progress {
                                        ui.add(
                                            ProgressBar::new(p)
                                                .fill(Color32::from_gray(90))
                                                .show_percentage(),
                                        );
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        if j.active {
                                            if ui
                                                .small_button(lang.pick("Отмена", "Cancel"))
                                                .clicked()
                                            {
                                                j.stop.store(true, Ordering::Relaxed);
                                            }
                                        } else {
                                            if let Some(p) = &j.path {
                                                open(lang, ui, p)
                                            }
                                            if j.unavailable {
                                                if ui
                                                    .button(lang.pick(
                                                        "Разрешить FFmpeg",
                                                        "Allow FFmpeg conversion",
                                                    ))
                                                    .clicked()
                                                {
                                                    retry = Some(Options {
                                                        convert: true,
                                                        ..j.options.clone()
                                                    })
                                                }
                                                if ui
                                                    .button(
                                                        lang.pick("Выбрать 720p", "Switch to 720p"),
                                                    )
                                                    .clicked()
                                                {
                                                    self.cfg.options = Options {
                                                        premiere: false,
                                                        height: 720,
                                                        video: "MP4".into(),
                                                        codec: "H.264".into(),
                                                        ..j.options.clone()
                                                    };
                                                }
                                            }
                                            if ui
                                                .small_button(lang.pick("Повторить", "Retry"))
                                                .clicked()
                                            {
                                                retry = Some(j.options.clone())
                                            }
                                        }
                                    });
                                });
                            });
                        }
                        if let Some(mut o) = retry {
                            o.paths = self.cfg.options.paths.clone();
                            self.enqueue(o)
                        }
                        ui.collapsing(
                            format!(
                                "{}  ·  {}",
                                lang.pick("История", "History"),
                                self.cfg.history.len()
                            ),
                            |ui| {
                                if ui
                                    .small_button(lang.pick("Очистить историю", "Clear history"))
                                    .clicked()
                                {
                                    self.cfg.history.clear();
                                    self.save_settings();
                                }
                                for (i, r) in self.cfg.history.iter().enumerate() {
                                    ui.push_id(i, |ui| {
                                        ui.label(&r.title);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(lang.message(&r.info));
                                            open(lang, ui, &r.path);
                                        });
                                    });
                                }
                            },
                        );
                    });
            });
    }
}
#[test]
fn contrast_in_both_system_themes() {
    let ctx = Context::default();
    style(&ctx);
    for theme in [Theme::Light, Theme::Dark] {
        let s = ctx.style_of(theme);
        assert_eq!(s.visuals.text_color(), Color32::WHITE);
        assert_eq!(s.visuals.extreme_bg_color, BG);
        assert!(s.visuals.widgets.inactive.weak_bg_fill.r() < 64);
    }
}
