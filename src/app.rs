use crate::{config::Config, dependencies, downloader, ffmpeg, metadata, models::*, process::*};
use eframe::egui;
use std::{
    path::PathBuf,
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver},
    },
    thread,
};
pub struct Job {
    pub options: Options,
    pub title: String,
    pub state: String,
    pub progress: Option<f32>,
    pub stop: Stop,
    pub active: bool,
    pub unavailable: bool,
    pub path: Option<PathBuf>,
    rx: Receiver<Event>,
    worker: Option<thread::JoinHandle<()>>,
}
pub enum Reply {
    Meta(String, Result<metadata::Meta, String>),
    Update(Result<String, String>),
}
pub struct App {
    pub cfg: Config,
    pub tools: [Option<PathBuf>; 3],
    pub jobs: Vec<Job>,
    pub note: String,
    pub preview: Option<(String, metadata::Meta, Option<egui::TextureHandle>)>,
    pub pending: Option<Receiver<Reply>>,
    pub settings: bool,
    pub editor: crate::presets::Editor,
    stop: Stop,
}
impl Default for App {
    fn default() -> Self {
        let cfg = Config::load();
        let tools = dependencies::tools(&cfg.options.paths);
        Self {
            cfg,
            settings: tools.contains(&None),
            editor: Default::default(),
            tools,
            jobs: vec![],
            note: String::new(),
            preview: None,
            pending: None,
            stop: Stop::default(),
        }
    }
}
impl App {
    pub fn save_settings(&mut self) {
        if let Err(e) = self.cfg.save() {
            self.note = e.to_string()
        }
    }
    pub fn inspect(&mut self, update: bool) {
        let Some(path) = self.tools[0].clone() else {
            self.settings = true;
            return;
        };
        self.cfg.options.url = Source::normalized(&self.cfg.options.url);
        let url = self.cfg.options.url.clone();
        if !update {
            let o = Options {
                url: url.clone(),
                ..Default::default()
            };
            if let Err(e) = o.validate(None) {
                self.note = e;
                return;
            }
        }
        self.note.clear();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let stop = self.stop.clone();
        thread::spawn(move || {
            let _ = tx.send(if update {
                Reply::Update(run(command(&path).arg("-U"), &stop, |_| {}))
            } else {
                Reply::Meta(url.clone(), metadata::get(&path, &url, &stop, true))
            });
        });
    }
    pub fn enqueue(&mut self, options: Options) {
        let duration = self
            .preview
            .as_ref()
            .filter(|p| p.0 == options.url)
            .and_then(|p| p.1.duration);
        if let Err(e) = options.validate(duration) {
            self.note = e;
            return;
        }
        if self.tools.contains(&None) {
            self.settings = true;
            self.note = "Укажите недостающие программы".into();
            return;
        }
        self.note.clear();
        self.save_settings();
        let tools = self.tools.clone().map(Option::unwrap);
        let (tx, rx) = mpsc::channel();
        let stop = Stop::default();
        let flag = stop.clone();
        let o = options.clone();
        let worker = thread::spawn(move || {
            let result = downloader::download(&o, &tools, &tx, &flag);
            let _ = tx.send(match result {
                Ok(p) => Event::Done(p),
                Err(_) if flag.load(Ordering::Relaxed) => Event::Cancelled,
                Err(e) if e == ffmpeg::ALLOW => Event::Unavailable,
                Err(e) => Event::Error(e),
            });
        });
        self.jobs.insert(
            0,
            Job {
                title: options.url.clone(),
                options,
                state: "Получение метаданных".into(),
                progress: None,
                stop,
                active: true,
                unavailable: false,
                path: None,
                rx,
                worker: Some(worker),
            },
        );
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some(Ok(reply)) = self.pending.as_ref().map(Receiver::try_recv) {
            self.pending = None;
            match reply {
                Reply::Meta(url, Ok(mut m)) => {
                    let image = m
                        .image
                        .take()
                        .map(|i| ctx.load_texture("cover", i, Default::default()));
                    self.preview = Some((url, m, image))
                }
                Reply::Meta(_, Err(e)) | Reply::Update(Err(e)) | Reply::Update(Ok(e)) => {
                    self.note = e
                }
            }
        }
        let mut changed = false;
        for j in &mut self.jobs {
            for event in j.rx.try_iter() {
                match event {
                    Event::Title(s) => j.title = s,
                    Event::Stage(s, p) => {
                        j.state = s;
                        j.progress = p
                    }
                    event => {
                        j.active = false;
                        j.progress = None;
                        j.state = match event {
                            Event::Done(path) => {
                                j.path = Some(path.clone());
                                self.cfg.history.insert(
                                    0,
                                    Record {
                                        title: j.title.clone(),
                                        info: j.options.summary(),
                                        path,
                                    },
                                );
                                self.cfg.history.truncate(100);
                                changed = true;
                                "Готово".into()
                            }
                            Event::Error(e) => format!("Ошибка · {e}"),
                            Event::Unavailable => {
                                j.unavailable = true;
                                "Нет совместимого потока. Снизьте разрешение или разрешите конвертацию.".into()
                            }
                            _ => "Отменено".into(),
                        };
                    }
                }
            }
        }
        if changed {
            self.save_settings()
        }
        if self.pending.is_some() || self.jobs.iter().any(|j| j.active) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for j in &self.jobs {
            j.stop.store(true, Ordering::Relaxed)
        }
        for j in &mut self.jobs {
            if let Some(w) = j.worker.take() {
                let _ = w.join();
            }
        }
        let _ = self.cfg.save();
    }
}
