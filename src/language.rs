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
            ("Нет имени файла", "Missing file name"),
            ("Слишком много копий", "Too many duplicate files"),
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
#[test]
fn switches() {
    assert_eq!(Language(true).message("MP3 · 192 кбит/с"), "MP3 · 192 kbps");
    assert_eq!(Language(false).message("Готово"), "Готово");
}
