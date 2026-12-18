use crate::{language::Language, models::Options};
use eframe::egui::{Color32, Frame, TextEdit, Ui};
use serde::{Deserialize, Serialize};

const PREMIERE: &str = "Premiere Pro";
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub enum Format {
    Video {
        container: String,
        height: u32,
        codec: String,
    },
    Audio {
        container: String,
        rate: u32,
    },
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub format: Format,
}
impl Format {
    fn from(o: &Options) -> Self {
        if o.audio {
            Self::Audio {
                container: o.music.clone(),
                rate: o.rate,
            }
        } else if o.preset() {
            Self::Video {
                container: "MP4".into(),
                height: 1080,
                codec: "H.264".into(),
            }
        } else {
            Self::Video {
                container: o.video.clone(),
                height: o.height,
                codec: o.codec.clone(),
            }
        }
    }
    fn apply(&self, o: &mut Options) {
        o.premiere = false;
        o.convert = false;
        match self {
            Self::Video {
                container,
                height,
                codec,
            } => {
                o.audio = false;
                o.video.clone_from(container);
                o.height = *height;
                o.codec.clone_from(codec);
            }
            Self::Audio { container, rate } => {
                o.audio = true;
                o.music.clone_from(container);
                o.rate = *rate;
            }
        }
    }
}
#[derive(Default)]
pub struct Editor {
    draft: Option<Draft>,
}
struct Draft {
    index: Option<usize>,
    name: String,
    options: Options,
    confirm: bool,
}
impl Draft {
    fn new(index: Option<usize>, name: String, f: &Format) -> Self {
        let mut options = Options::default();
        f.apply(&mut options);
        Self {
            index,
            name,
            options,
            confirm: false,
        }
    }
}
fn unique(name: &str, index: Option<usize>, list: &[Preset]) -> bool {
    let name = name.trim().to_lowercase();
    !name.is_empty()
        && name != PREMIERE.to_lowercase()
        && !list
            .iter()
            .enumerate()
            .any(|(i, p)| Some(i) != index && p.name.to_lowercase() == name)
}
pub fn show(
    ui: &mut Ui,
    l: Language,
    o: &mut Options,
    list: &mut Vec<Preset>,
    editor: &mut Editor,
) -> bool {
    let mut changed = false;
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.strong(l.pick("Пресеты", "Presets"));
        if ui.selectable_label(o.preset(), PREMIERE).clicked() {
            o.audio = false;
            o.premiere = true;
            o.convert = false;
            changed = true;
        }
        for (i, p) in list.iter().enumerate() {
            ui.push_id(i, |ui| {
                let mut settings = Options::default();
                p.format.apply(&mut settings);
                if ui
                    .selectable_label(!o.preset() && Format::from(o) == p.format, &p.name)
                    .on_hover_text(l.message(&settings.summary()))
                    .clicked()
                {
                    p.format.apply(o);
                    changed = true;
                }
                if ui.small_button(l.pick("Изменить", "Edit")).clicked() {
                    editor.draft = Some(Draft::new(Some(i), p.name.clone(), &p.format));
                }
            });
        }
        if ui.button(l.pick("+ Создать", "+ New")).clicked() {
            editor.draft = Some(Draft::new(None, String::new(), &Format::from(o)));
        }
    });
    if let Some(d) = editor.draft.as_mut() {
        let mut close = false;
        ui.push_id("preset editor", |ui| {
            Frame::new()
                .fill(Color32::from_gray(27))
                .inner_margin(12)
                .corner_radius(8)
                .show(ui, |ui| {
                    ui.add(
                        TextEdit::singleline(&mut d.name)
                            .hint_text(l.pick("Название пресета", "Preset name"))
                            .char_limit(48)
                            .desired_width(ui.available_width()),
                    );
                    crate::ui::format_controls(l, ui, &mut d.options);
                    let valid = unique(&d.name, d.index, list);
                    let incompatible = d.options.format() == "WebM"
                        && matches!(d.options.codec.as_str(), "H.264" | "H.265");
                    if !valid && !d.name.trim().is_empty() {
                        ui.label(l.pick("Это название уже занято", "Name already in use"));
                    }
                    if incompatible {
                        ui.label(l.pick(
                            "Для WebM выберите VP9, AV1 или Авто",
                            "Choose VP9, AV1 or Auto for WebM",
                        ));
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                valid && !incompatible,
                                eframe::egui::Button::new(
                                    l.pick("Сохранить и выбрать", "Save and apply"),
                                ),
                            )
                            .clicked()
                        {
                            let item = Preset {
                                name: d.name.trim().into(),
                                format: Format::from(&d.options),
                            };
                            item.format.apply(o);
                            if let Some(i) = d.index {
                                list[i] = item
                            } else {
                                list.push(item)
                            }
                            changed = true;
                            close = true;
                        }
                        if ui.button(l.pick("Отмена", "Cancel")).clicked() {
                            close = true
                        }
                        if let Some(i) = d.index
                            && ui
                                .button(if d.confirm {
                                    l.pick("Подтвердить удаление", "Confirm deletion")
                                } else {
                                    l.pick("Удалить", "Delete")
                                })
                                .clicked()
                        {
                            if d.confirm {
                                list.remove(i);
                                changed = true;
                                close = true
                            } else {
                                d.confirm = true;
                            }
                        }
                    });
                });
        });
        if close {
            editor.draft = None;
        }
    }
    changed
}

#[test]
fn preset_roundtrip() {
    let mut o = Options {
        url: "https://youtu.be/example".into(),
        clip: true,
        start: "00:01:00".into(),
        ..Default::default()
    };
    let video = Format::from(&o);
    let p = Preset {
        name: "Звук".into(),
        format: Format::Audio {
            container: "MP3".into(),
            rate: 320,
        },
    };
    let config = crate::config::Config {
        presets: vec![p],
        ..Default::default()
    };
    let saved = serde_json::to_string(&config).unwrap();
    let loaded: crate::config::Config = serde_json::from_str(&saved).unwrap();
    let list = loaded.presets;
    assert!(!unique(" звук ", None, &list));
    assert!(unique("звук", Some(0), &list));
    assert!(!unique("Premiere PRO", None, &list));
    list[0].format.apply(&mut o);
    assert!(o.audio);
    assert_eq!(o.rate, 320);
    video.apply(&mut o);
    assert_eq!(o.codec, "H.264");
    assert!(!o.audio);
    assert!(!o.preset());
    assert!(o.clip);
    assert_eq!(o.start, "00:01:00");
    assert_eq!(o.url, "https://youtu.be/example");
    let old: crate::config::Config = serde_json::from_str(r#"{"english":true}"#).unwrap();
    assert!(old.presets.is_empty() && old.english);
}
