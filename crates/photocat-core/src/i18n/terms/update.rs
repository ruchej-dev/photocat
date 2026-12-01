//! The version, the “About” card and the update check (M34): the words of a release, not of a
//! screen the owner works in every day.

/// The words of this area, English source → Russian text.
pub const TERMS: &[(&str, &str)] = &[
    // --- settings: general (M34.1, M34.8) --------------------------------------
    ("General", "Общие"),
    ("Version", "Версия"),
    ("About", "О программе"),
    ("built from commit {} · {}", "собрано из коммита {} · {}"),
    (
        "About photocat",
        "О программе photocat",
    ),
    (
        "the full text is in the card and in the package",
        "полный текст — в карточке и в пакете",
    ),
    ("Where the files are", "Где лежат файлы"),
    ("Database", "База"),
    ("Program", "Программа"),
    ("Copy the diagnostics", "Скопировать диагностику"),
    (
        "the diagnostics are copied to the clipboard",
        "диагностика скопирована в буфер обмена",
    ),
    ("Site", "Сайт"),
    ("Repository", "Репозиторий"),
    ("Changelog", "Список изменений"),
    ("commit {} · schema {} · {}", "коммит {} · схема {} · {}"),
    ("Licence: {}", "Лицензия: {}"),
    ("built {} · commit {} · release asset: {}", "сборка {} · коммит {} · файл релиза: {}"),
    ("cannot open the browser: {}", "не удалось открыть браузер: {}"),

    // --- the update check (M34.3) ----------------------------------------------
    ("Updates", "Обновления"),
    (
        "Look for updates? The request goes to GitHub and carries nothing about your photos: \
         no path, no name, no count. It reveals an IP, exactly as a manual download does.",
        "Проверять обновления? Запрос уходит на GitHub и не несёт ничего о ваших фотографиях: \
         ни пути, ни имени, ни количества. Виден только IP — как при ручном скачивании.",
    ),
    ("Yes, look for updates", "Да, проверять обновления"),
    ("No, never", "Нет, никогда"),
    (
        "One request a day (or a week) to api.github.com; the answer is cached with its ETag, \
         so “no news” costs no rate limit. Nothing is sent about the archive.",
        "Один запрос в день (или в неделю) к api.github.com; ответ хранится с его ETag, \
         поэтому «нет новостей» не тратит лимит. Об архиве не отправляется ничего.",
    ),
    ("last check: {}", "последняя проверка: {}"),
    ("never checked yet", "ещё не проверялось"),
    ("Never", "Никогда"),
    ("Once a day", "Раз в день"),
    ("Once a week", "Раз в неделю"),
    ("Only by hand", "Только вручную"),
    ("What's new in {}", "Что нового в {}"),
    ("a newer release: {} (this build is {})", "вышел новый релиз: {} (эта сборка — {})"),
    ("{} is the newest release", "{} — последний релиз"),
    (
        "no news: {} is the newest (the answer is not modified)",
        "новостей нет: {} — последний (ответ не изменился)",
    ),
    ("the check did not answer: {}", "проверка не ответила: {}"),
    ("Update {}", "Обновление {}"),

    // --- the “What's new” card (M34.4, M34.5) -----------------------------------
    ("photocat {} is out", "вышла версия photocat {}"),
    (
        "this build is {} · the release is from {}",
        "эта сборка — {} · релиз от {}",
    ),
    ("What's new", "Что нового"),
    ("the release has no notes", "у релиза нет описания"),
    (
        "this release has no file for this system — open the release page",
        "для этой системы в релизе нет файла — откройте страницу релиза",
    ),
    ("Open the release file", "Открыть файл релиза"),
    ("also in the release: {}", "в релизе также: {}"),
    ("Open the release page", "Открыть страницу релиза"),
    ("Release page", "Страница релиза"),
    ("Later", "Позже"),
    (
        "Unpack the folder over the old one and start photocat-start.cmd.",
        "Распакуйте папку поверх старой и запустите photocat-start.cmd.",
    ),
    (
        "Open the .dmg and drag photocat.app into Applications.",
        "Откройте .dmg и перетащите photocat.app в «Программы».",
    ),
    (
        "Unpack the folder over the old one, or install the .deb with the system's package manager.",
        "Распакуйте папку поверх старой или установите .deb менеджером пакетов системы.",
    ),
    (
        "Open the release page and take the file for this system.",
        "Откройте страницу релиза и возьмите файл для этой системы.",
    ),
];
