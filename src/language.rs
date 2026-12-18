use grab_engine::{Error, Stage};

#[derive(Clone, Copy)]
pub struct Language(pub bool);
impl Language {
    pub fn pick(self, ru: &'static str, en: &'static str) -> &'static str {
        if self.0 { en } else { ru }
    }
    // Translate app-generated messages at display time, including saved summaries from v0.1.
    pub fn message(self, text: &str) -> String {
        if !self.0 || text.is_ascii() {
            return text.into();
        }
        let mut result = text.to_owned();
        for (ru, en) in [
            (
                "Укажите недостающие программы",
                "Select the missing executables",
            ),
            ("Получение метаданных", "Reading metadata"),
            ("Готово", "Completed"),
            ("Ошибка ·", "Error ·"),
            (
                "Нет совместимого потока. Снизьте разрешение или разрешите конвертацию.",
                "No compatible stream. Lower the resolution or allow conversion.",
            ),
            ("Отменено", "Cancelled"),
            ("Объединение и обработка", "Merging and processing"),
            ("Загрузка", "Downloading"),
            ("осталось", "ETA"),
            (
                "yt-dlp не сообщил путь к файлу",
                "yt-dlp returned no file path",
            ),
            (
                "Источник требует полной загрузки",
                "This source requires a full download",
            ),
            ("Нарезка FFmpeg", "Cutting with FFmpeg"),
            ("Выберите папку для загрузок", "Choose a download folder"),
            ("Нет аудиопотока", "No audio stream"),
            ("Нет видеопотока", "No video stream"),
            ("Конвертация", "Converting"),
            (
                "Упаковка без перекодирования",
                "Remuxing without re-encoding",
            ),
            ("МБ (исходник)", "MB (source)"),
            ("кбит/с", "kbps"),
            ("Макс.", "Best"),
            (
                "Вставьте ссылку на видео YouTube, Instagram (Reels, /p/, /tv/) или TikTok",
                "Paste a YouTube, Instagram (reel, /p/, /tv/) or TikTok video link",
            ),
            (
                "Для WebM выберите VP9, AV1 или Авто",
                "Choose VP9, AV1 or Auto for WebM",
            ),
            ("Авто", "Auto"),
            ("Укажите время в формате HH:MM:SS", "Enter time as HH:MM:SS"),
            (
                "Проверьте конец фрагмента и длительность ролика",
                "Check the end time and video length",
            ),
        ] {
            if result.contains(ru) {
                result = result.replace(ru, en);
            }
        }
        result
    }
}
// Engine codes become Russian text here. Language::message translates it when it is shown.
pub fn error(e: &Error) -> String {
    match e {
        Error::UnsupportedUrl => {
            "Вставьте ссылку на видео YouTube, Instagram (Reels, /p/, /tv/) или TikTok"
        }
        Error::MissingFolder => "Выберите папку для загрузок",
        Error::InvalidTime => "Укажите время в формате HH:MM:SS",
        Error::InvalidRange => "Проверьте конец фрагмента и длительность ролика",
        Error::IncompatibleCodec => "Для WebM выберите VP9, AV1 или Авто",
        Error::MissingTools(_) => "Укажите недостающие программы",
        Error::ConversionRequired => {
            "Нет совместимого потока. Снизьте разрешение или разрешите конвертацию."
        }
        Error::NoAudio => "Нет аудиопотока",
        Error::NoVideo => "Нет видеопотока",
        Error::NoOutput => "yt-dlp не сообщил путь к файлу",
        Error::Cancelled => "Отменено",
        Error::InvalidRequest(_) | Error::Tool(_) | Error::Io(_) => return e.to_string(),
    }
    .into()
}
pub fn stage(s: &Stage) -> String {
    match s {
        Stage::ReadingInfo => "Получение метаданных",
        Stage::Downloading { speed, eta } => {
            let mut text = String::from("Загрузка");
            if let Some(speed) = speed {
                text += &format!(" · {speed}");
            }
            if let Some(eta) = eta {
                text += &format!(" · осталось {eta}");
            }
            return text;
        }
        Stage::Processing => "Объединение и обработка",
        Stage::FullDownload => "Источник требует полной загрузки",
        Stage::Cutting => "Нарезка FFmpeg",
        Stage::Converting { encoder } => return format!("Конвертация · {encoder}"),
        Stage::Remuxing => "Упаковка без перекодирования",
    }
    .into()
}
#[test]
fn engine_texts_are_translated() {
    let downloading = Stage::Downloading {
        speed: Some("2MB/s".into()),
        eta: Some("01:20".into()),
    };
    assert_eq!(stage(&downloading), "Загрузка · 2MB/s · осталось 01:20");
    let mut texts = vec![stage(&downloading)];
    texts.extend(
        [
            Stage::ReadingInfo,
            Stage::Processing,
            Stage::FullDownload,
            Stage::Cutting,
            Stage::Converting { encoder: "libx264" },
            Stage::Remuxing,
        ]
        .iter()
        .map(stage),
    );
    texts.extend(
        [
            Error::UnsupportedUrl,
            Error::MissingFolder,
            Error::InvalidTime,
            Error::InvalidRange,
            Error::IncompatibleCodec,
            Error::MissingTools(vec![]),
            Error::ConversionRequired,
            Error::NoAudio,
            Error::NoVideo,
            Error::NoOutput,
            Error::Cancelled,
        ]
        .iter()
        .map(error),
    );
    for text in texts {
        assert!(!text.is_ascii() && Language(false).message(&text) == text);
        let english = Language(true).message(&text);
        assert!(
            !english.chars().any(|c| ('а'..='я').contains(&c)),
            "{english}"
        );
    }
}
#[test]
fn switches() {
    assert_eq!(Language(true).message("MP3 · 192 кбит/с"), "MP3 · 192 kbps");
    assert_eq!(Language(false).message("Готово"), "Готово");
}
