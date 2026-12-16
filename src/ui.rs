use crate::{
    app::App,
    dependencies::{self, NAMES},
    models::Options,
    timecode,
};
use eframe::egui::*;
use std::{path::Path, sync::atomic::Ordering};
const MINT: Color32 = Color32::from_rgb(99, 229, 193);
const BG: Color32 = Color32::from_rgb(16, 19, 26);
pub fn style(ctx: &Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.extreme_bg_color = BG;
    v.selection.bg_fill = Color32::from_rgb(27, 98, 92);
    v.widgets.inactive.bg_fill = Color32::from_rgb(48, 55, 71);
    v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
    v.override_text_color = Some(Color32::from_rgb(228, 234, 245));
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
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
        .fill(Color32::from_rgb(28, 33, 44))
        .corner_radius(13)
        .inner_margin(15)
}
fn choose<T: PartialEq + Clone + ToString>(ui: &mut Ui, id: &str, value: &mut T, choices: &[T]) {
    let label = |v: &T| match id {
        "Высота" if v.to_string() == "0" => "Макс.".into(),
        "Высота" => format!("{}p", v.to_string()),
        "Битрейт" => format!("{} кбит/с", v.to_string()),
        _ => v.to_string(),
    };
    ComboBox::from_id_salt(id)
        .selected_text(label(value))
        .show_ui(ui, |ui| {
            for v in choices {
                ui.selectable_value(value, v.clone(), label(v));
            }
        });
}
fn select(ui: &mut Ui, id: &str, v: &mut String, items: &[&str]) {
    choose(
        ui,
        id,
        v,
        &items.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
    )
}
fn controls(ui: &mut Ui, o: &mut Options, d: Option<f64>) {
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(o.preset(), "Premiere Pro").clicked() {
            o.audio = false;
            o.premiere = true;
            o.convert = false
        }
        if ui
            .selectable_label(!o.audio && !o.premiere, "Видео")
            .clicked()
        {
            o.audio = false;
            o.premiere = false
        }
        ui.selectable_value(&mut o.audio, true, "Аудио");
    });
    if o.preset() {
        ui.colored_label(MINT, "MP4    /    H.264 + AAC    /    до 1080p");
        ui.weak("Без перекодирования при наличии совместимых потоков");
    } else {
        ui.horizontal_wrapped(|ui| {
            if o.audio {
                select(ui, "Аудио", &mut o.music, &["MP3", "WAV", "M4A"]);
                if o.music != "WAV" {
                    choose(ui, "Битрейт", &mut o.rate, &[128, 192, 256, 320]);
                }
            } else {
                select(ui, "Видео", &mut o.video, &["MP4", "MKV", "WebM"]);
                choose(
                    ui,
                    "Высота",
                    &mut o.height,
                    &[360, 480, 720, 1080, 1440, 2160, 0],
                );
                select(
                    ui,
                    "Кодек",
                    &mut o.codec,
                    &["Авто", "H.264", "H.265", "VP9", "AV1"],
                );
            }
        });
    }
    ui.separator();
    ui.checkbox(&mut o.clip, "Скачать фрагмент");
    if o.clip {
        ui.horizontal_wrapped(|ui| {
            for (name, t) in [("Начало", &mut o.start), ("Конец", &mut o.end)] {
                ui.label(name);
                ui.add(
                    TextEdit::singleline(t)
                        .desired_width(85.)
                        .font(TextStyle::Monospace),
                );
            }
            match timecode::range(&o.start, &o.end, d) {
                Ok(t) => ui.colored_label(MINT, timecode::show(t)),
                Err(e) => ui.colored_label(Color32::LIGHT_RED, e),
            };
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut o.accurate, false, "Быстро");
            ui.selectable_value(&mut o.accurate, true, "Точно");
            ui.weak(if o.accurate {
                "Перекодирование займёт больше времени"
            } else {
                "Возможен сдвиг до ключевого кадра"
            });
        });
    }
    ui.horizontal(|ui| {
        if ui.button("Папка…").clicked()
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
fn open(ui: &mut Ui, path: &Path) {
    if ui.small_button("Открыть").clicked() {
        dependencies::open(path)
    }
    if ui.small_button("В папку").clicked()
        && let Some(dir) = path.parent()
    {
        dependencies::open(dir)
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(20))
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(MINT, RichText::new("↓").size(27.).strong());
                            ui.heading("Media Downloader");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.toggle_value(&mut self.settings, "Настройки");
                            });
                        });
                        if self.settings {
                            card().show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Сегменты");
                                    ui.add(
                                        DragValue::new(&mut self.cfg.options.segments)
                                            .range(1..=32),
                                    );
                                    ui.label("H.264");
                                    select(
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
                                                .add_filter("Программа", &["exe"])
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
                                            ui.colored_label(Color32::LIGHT_RED, "Не найдено");
                                        }
                                    });
                                }
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .add_enabled(
                                            self.pending.is_none()
                                                && !self.jobs.iter().any(|j| j.active),
                                            Button::new("Обновить yt-dlp"),
                                        )
                                        .clicked()
                                    {
                                        self.inspect(true)
                                    }
                                    if ui.button("Сохранить").clicked() {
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
                                        .hint_text("Ссылка на YouTube")
                                        .desired_width((ui.available_width() - 220.).max(150.)),
                                );
                                if ui.button("Вставить").clicked() {
                                    match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                                        Ok(s) => self.cfg.options.url = s.trim().into(),
                                        Err(e) => self.note = e.to_string(),
                                    }
                                }
                                if self.pending.is_some() {
                                    ui.spinner();
                                } else if ui.button("Сведения").clicked() {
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
                                        ui.weak(&m.details);
                                    });
                                });
                            }
                            controls(
                                ui,
                                &mut self.cfg.options,
                                current.and_then(|p| p.1.duration),
                            );
                            if ui
                                .add_sized(
                                    [ui.available_width(), 40.],
                                    Button::new(RichText::new("Скачать").strong().color(BG))
                                        .fill(MINT)
                                        .corner_radius(9),
                                )
                                .clicked()
                            {
                                self.cfg.options.url = self.cfg.options.url.trim().into();
                                self.enqueue(self.cfg.options.clone());
                            }
                            if !self.note.is_empty() {
                                ui.colored_label(Color32::LIGHT_YELLOW, &self.note);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.strong(format!(
                                "Очередь  ·  {}",
                                self.jobs.iter().filter(|j| j.active).count()
                            ));
                            if !self.jobs.is_empty()
                                && ui.small_button("Убрать завершённые").clicked()
                            {
                                self.jobs.retain(|j| j.active)
                            }
                        });
                        if self.jobs.is_empty() {
                            ui.weak("Здесь появятся ваши загрузки");
                        }
                        let mut retry = None;
                        for (id, j) in self.jobs.iter_mut().enumerate() {
                            ui.push_id(id, |ui| {
                                card().show(ui, |ui| {
                                    ui.strong(&j.title);
                                    ui.weak(j.options.summary());
                                    ui.horizontal_wrapped(|ui| {
                                        if j.active && j.progress.is_none() {
                                            ui.spinner();
                                        }
                                        ui.label(&j.state);
                                    });
                                    if let Some(p) = j.progress {
                                        ui.add(ProgressBar::new(p).fill(MINT).show_percentage());
                                    }
                                    ui.horizontal_wrapped(|ui| {
                                        if j.active {
                                            if ui.small_button("Отмена").clicked() {
                                                j.stop.store(true, Ordering::Relaxed);
                                            }
                                        } else {
                                            if let Some(p) = &j.path {
                                                open(ui, p)
                                            }
                                            if j.unavailable {
                                                if ui.button("Разрешить FFmpeg").clicked()
                                                {
                                                    retry = Some(Options {
                                                        convert: true,
                                                        ..j.options.clone()
                                                    })
                                                }
                                                if ui.button("Выбрать 720p").clicked() {
                                                    self.cfg.options = Options {
                                                        premiere: false,
                                                        height: 720,
                                                        video: "MP4".into(),
                                                        codec: "H.264".into(),
                                                        ..j.options.clone()
                                                    };
                                                }
                                            }
                                            if ui.small_button("Повторить").clicked() {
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
                            format!("История  ·  {}", self.cfg.history.len()),
                            |ui| {
                                if ui.small_button("Очистить историю").clicked() {
                                    self.cfg.history.clear();
                                    self.save_settings();
                                }
                                for (i, r) in self.cfg.history.iter().enumerate() {
                                    ui.push_id(i, |ui| {
                                        ui.label(&r.title);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.weak(&r.info);
                                            open(ui, &r.path);
                                        });
                                    });
                                }
                            },
                        );
                    });
            });
    }
}
