//! The CLI: the help text, the reports and the command messages.

/// The `--help` text in both languages: the pair lives here so the menu cannot drift away from
/// the table and the English variant does not exist apart from the Russian one (M21.6).
/// `.0` is the English source, `.1` the Russian text.
pub const USAGE: (&str, &str) = (
    r#"photocat — media archive cataloguer

subcommands:
  index <folder> [--jobs N] [--readers N] [--db PATH] [--diag]
                                            index a folder; --readers overrides the medium,
                                            --diag prints where the time went
  stats [--db PATH]                        index statistics
  dupes [--max-dist N] [--csv FILE] [--plan FILE]
                                            find duplicates and similar shots, export the decisions
  organize --out DIR [--by day|month|event] [--name TEMPLATE] [--exclude-dup] [--apply]
                                            plan (and apply) the showcase: by day, month or
                                            event; names from {date} {time} {camera} {tag}
  verify <a> <b> [--jobs N] [--all]        compare two copies: size → sha256, report
  verify --manifest FILE <folder>          check a folder against a sha256 manifest
  manifest [DIR] [--out FILE] [--jobs N]  snapshot a folder in sha256sum format
  embed [--jobs N] [--batch N] [--refresh] [--retag]  CLIP embeddings and tags (local model);
                                            --refresh recomputes vectors, --retag — tags only
  tags [--list] [--add LABEL --prompt TEXT] [--enable ID] [--disable ID] [--rm ID]
       [--export FILE] [--import FILE] [--reset]
                                            the model's tag dictionary: labels, prompts, order
  faces [--jobs N] [--threshold X] [--dry-run] [--recluster] [--list] [--quarantine]
                                            people: detection, embeddings, groups
  faces download --yes | label --id N --name NAME | split --id N
        | confirm --id N | reject --id N | confirm --all | reject --all
                                            face weights, name a group, split a face out,
                                            answer the quarantine
  ocr [--jobs N] [--all] [--dry-run] [--file PATH]
                                            text from documents and screenshots (tesseract)
  search <query> [--top N] [--text]        semantic search or search in the text on photos
  clusters [--k N] [--out FILE]             CLIP clusters → report with examples
  eval --folder DIR --out DIR [--sample N]  labelled check: labels.csv and contact sheets
  eval --labels FILE                        metrics of a labelled sample (top-1/top-3)
  albums list [--tree] | new --name NAME [--parent ID] [--note TEXT]
         | rename --id N --name NAME | move --id N --parent ID [--position K]
         | add|remove --id N PATH... | delete --id N [--yes] | show --id N [--tree]
                                            albums: the tree and the file order; DB rows only
  export --album N --out DIR [--name TEMPLATE] [--apply]
                                            export an album as file copies; the structure and
                                            order follow the album, {n}_{orig}
  models [list|check|download --id ID --yes]
                                            the model catalogue, checking and downloading weights
  settings [--models-dir DIR] [--model ID] [--max-model-mb N] [--ocr-lang L] [--lang en|ru]
           [--face-threshold X] [--ffmpeg PATH] [--ffprobe PATH] [--tesseract PATH]
                                            show or change the settings
  doctor [--probe]                         what the machine has: programs, OCR languages, model;
                                            --probe measures each folder's medium now
  --version [--json]                       the version, the build date and the release asset
  --check-updates                          ask GitHub for the newest release and print it
  gui [--shots DIR]                         the graphical interface (default); --shots saves every
                                            screen the documentation shows as a picture

default: GUI"#,
    r#"photocat — каталогизатор медиаархива

подкоманды:
  index <каталог> [--jobs N] [--readers N] [--db PATH] [--diag]
                                            проиндексировать каталог; --readers задаёт число
                                            читателей, --diag печатает, куда ушло время
  stats [--db PATH]                        статистика по индексу
  dupes [--max-dist N] [--csv FILE] [--plan FILE]
                                            найти дубли и похожие снимки, выгрузить решения
  organize --out DIR [--by day|month|event] [--name ШАБЛОН] [--exclude-dup] [--apply]
                                            план (и применение) витрины: по дням, месяцам или
                                            событиям; имена из {date} {time} {camera} {tag}
  verify <a> <b> [--jobs N] [--all]        сверка двух копий: размер → sha256, отчёт
  verify --manifest FILE <каталог>         проверить каталог по слепку sha256
  manifest [DIR] [--out FILE] [--jobs N]  слепок каталога в формате sha256sum
  embed [--jobs N] [--batch N] [--refresh] [--retag]  CLIP-эмбеддинги и теги (модель локальная);
                                            --refresh пересчитывает векторы, --retag — только теги
  tags [--list] [--add МЕТКА --prompt ТЕКСТ] [--enable ID] [--disable ID] [--rm ID]
       [--export FILE] [--import FILE] [--reset]
                                            словарь тегов модели: метки, промпты, порядок
  faces [--jobs N] [--threshold X] [--dry-run] [--recluster] [--list] [--quarantine]
                                            лица: детекция, эмбеддинги, группы
  faces download --yes | label --id N --name ИМЯ | split --id N
        | confirm --id N | reject --id N | confirm --all | reject --all
                                            веса лиц, подпись группы, разъединить лицо,
                                            ответить на карантин
  ocr [--jobs N] [--all] [--dry-run] [--file PATH]
                                            текст с документов и скриншотов (tesseract)
  search <запрос> [--top N] [--text]        смысловой поиск или поиск по тексту на фото
  clusters [--k N] [--out FILE]             кластеры CLIP → отчёт с примерами
  eval --folder DIR --out DIR [--sample N]  выборка для разметки: labels.csv и листы
  eval --labels FILE                        метрики по размеченной выборке (top-1/top-3)
  albums list [--tree] | new --name ИМЯ [--parent ID] [--note ТЕКСТ]
         | rename --id N --name ИМЯ | move --id N --parent ID [--position K]
         | add|remove --id N PATH... | delete --id N [--yes] | show --id N [--tree]
                                            альбомы: дерево и порядок файлов; только строки БД
  export --album N --out DIR [--name ШАБЛОН] [--apply]
                                            выгрузить альбом копиями файлов;
                                            структура и порядок как в альбоме, {n}_{orig}
  models [list|check|download --id ID --yes]
                                            каталог моделей, проверка и загрузка весов
  settings [--models-dir DIR] [--model ID] [--max-model-mb N] [--ocr-lang L] [--lang en|ru]
           [--face-threshold X] [--ffmpeg PATH] [--ffprobe PATH] [--tesseract PATH]
                                            показать или изменить настройки
  doctor [--probe]                         что есть на машине: программы, языки OCR, модель;
                                            --probe измеряет носитель каждого каталога сейчас
  --version [--json]                       версия, дата сборки и файл релиза для этой системы
  --check-updates                          спросить у GitHub последний релиз и напечатать его
  gui [--shots DIR]                         графический интерфейс (по умолчанию); --shots сохраняет
                                            каждый экран документации картинкой

по умолчанию: GUI"#,
);

/// The words of this area, English source → Russian text.
pub const TERMS: &[(&str, &str)] = &[
    // --- CLI: the help text ---------------------------------------------------
    USAGE,
    // --- CLI: reports and command messages (M21.6) -----------------------------
    ("stopped: ", "остановлено: "),
    ("indexed {}/{} files ({}), unchanged {}, errors {}, {} s", "проиндексировано {}/{} файлов ({}), без изменений {}, ошибок {}, за {} с"),
    ("indexing: {}/{} files, {} errors", "индексация: {}/{} файлов, ошибок {}"),
    ("a folder is needed: photocat index <folder>", "нужен каталог: photocat index <каталог>"),
    (
        " ({} read twice: larger than one worker's share)",
        " ({} прочитано дважды: больше доли одного потока)",
    ),
    (
        " · the hashes changed: every file was read again",
        " · хеши изменились: все файлы прочитаны заново",
    ),
    ("the medium reads {} · {}", "носитель читает {} · {}"),
    ("{}/s", "{}/с"),
    ("Photos 1/2", "Фото 1/2"),
    ("Videos 2/2", "Видео 2/2"),
    (" · {}: {} ({}) in {} s", " · {}: {} ({}) за {} с"),
    ("kind", "тип"),
    ("files", "файлов"),
    ("size", "объём"),
    // --- M40.1: the diagnostics of an index run -------------------------------
    ("diagnostics", "диагностика"),
    (
        "{} streaming · {} scattered",
        "{} потоком · {} вразброс",
    ),
    ("{}: now {}", "{}: сейчас {}"),
    (
        "  host: {} · {} · {} RAM, {} available · ffmpeg {}",
        "  машина: {} · {} · ОЗУ {}, свободно {} · ffmpeg {}",
    ),
    (
        "  readers: {} of {} threads · the medium gives {}",
        "  читателей: {} из {} потоков · носитель даёт {}",
    ),
    (
        "  readers: {} of {} threads · forced, the medium would give {}",
        "  читателей: {} из {} потоков · задано вручную, носитель дал бы {}",
    ),
    ("  medium: {}", "  носитель: {}"),
    (
        "  folder: {} · preview {} px · hash {} (stored {})",
        "  каталог: {} · превью {} px · хеш {} (в базе {})",
    ),
    (
        "  timed {}: videos {} · probe {} s · cover {} s · hash {} s · covers written {}, reused {}, from the start {}",
        "  измерено {}: видео {} · опрос {} с · обложка {} с · хеш {} с · обложек создано {}, готовых {}, с начала {}",
    ),
    (
        "  {}: {}, {} s, {} s a file",
        "  {}: {}, {} с, {} с на файл",
    ),
    ("  slowest:", "  самые медленные:"),
    ("    {} s  {}", "    {} с  {}"),
    ("  no failures", "  ошибок нет"),
    ("  failures: {}", "  ошибок: {}"),
    ("    failure: {}", "    ошибка: {}"),
    // --- the split of the database file (`stats --tables`, M33.6) -------------
    ("object", "объект"),
    ("pages", "страниц"),
    ("share", "доля"),
    (
        "page {} B · {} pages · file {}, of which {} is free · auto-vacuum {}",
        "страница {} Б · {} страниц · файл {}, из него свободно {} · авто-вакуум {}",
    ),
    ("none", "нет"),
    ("full", "полный"),
    ("incremental", "инкрементальный"),
    ("total: {} files, {}", "всего: {} файлов, {}"),
    ("switched off: {} — {}", "выключен: {} — {}"),
    ("shown: {}", "показано: {}"),
    (
        "{} is switched off: its files are hidden and indexing skipped it — switch it on in the folder list",
        "{} выключен: его файлы скрыты, индексация его пропустила — включите его в списке каталогов",
    ),
    ("without a capture date: {}", "без даты съёмки: {}"),
    ("without a perceptual hash: {}", "без перцептивного хеша: {}"),
    ("unique sha256: {}  (exact copies: {})", "уникальных sha256: {}  (точных копий: {})"),
    ("unique dhash: {}", "уникальных dhash: {}"),
    ("videos with a duration: {}, {} in total", "видео с длительностью: {}, суммарно {}"),
    ("files with recognised text: {}, characters: {}", "файлов с распознанным текстом: {}, знаков: {}"),
    ("exact copy", "точная копия"),
    ("similar shot", "похожий снимок"),
    ("exact copies — no difference", "точные копии — разницы нет"),
    ("the differences are small — choose by eye", "отличия небольшие — выбирайте глазами"),
    ("sharper than the rest by {}%", "резче остальных на {}%"),
    ("sharper than the rest", "резче остальных"),
    ("more pixels", "больше по разрешению"),
    ("larger file", "крупнее файл"),
    ("groups: {}, files in them: {}, potentially spare: {}", "групп: {}, файлов в них: {}, потенциально лишнего: {}"),
    ("marked spare: {}, would free {}", "помечено лишними: {}, освободится {}"),
    ("#{} [{}] files: {}, duplicates worth {} · advice: {} — {}", "#{} [{}] файлов: {}, дублей на {} · совет: {} — {}"),
    ("… and {} more groups (full list: --csv)", "… и ещё {} групп (полный список: --csv)"),
    ("full list: {}", "полный список: {}"),
    ("decision plan: {}", "план решения: {}"),
    ("no text candidates: every photo has a camera and no document tag", "кандидатов на текст нет: все снимки с камерой и без тега документа"),
    ("recognised {} of {} files, {} characters, {} errors, {} s", "распознано {} из {} файлов, знаков {}, ошибок {}, за {} с"),
    (" ({} skipped, text already there)", " (пропущено {}, текст уже есть)"),
    ("candidates: {} of {} photos; tesseract ({}): {}", "кандидатов: {} из {} снимков; tesseract ({}): {}"),
    ("not found", "не найден"),
    ("OCR: {}/{} files, {} errors — {}", "OCR: {}/{} файлов, ошибок {} — {}"),
    ("scanned {} of {} photos, {} faces, {} clusters, {} errors, {} s", "просканировано {} из {} снимков, лиц {}, кластеров {}, ошибок {}, за {} с"),
    (" ({} skipped, already scanned)", " (пропущено {}, уже просканировано)"),
    ("{} faces, {} groups, {} pinned by hand, {} s", "лиц {}, групп {}, из них закреплено вручную {}, за {} с"),
    ("face model downloaded: {} files, {}", "модель лиц скачана: файлов {}, {}"),
    ("a group number and a name are needed: faces label --id N --name NAME", "нужны номер группы и имя: faces label --id N --name ИМЯ"),
    ("group {}: “{}”", "группа {}: «{}»"),
    ("a face number is needed: faces split --id N", "нужен номер лица: faces split --id N"),
    ("face {} split into group {}", "лицо {} отделено в группу {}"),
    ("not downloaded — “Settings” or faces download --yes", "не скачана — «Настройки» или faces download --yes"),
    ("photos: {}, still without faces: {}; face model: {}", "снимков: {}, ещё без лиц: {}; модель лиц: {}"),
    ("no face groups yet: run photocat faces", "групп лиц нет: запустите photocat faces"),
    ("(no name)", "(без имени)"),
    ("{} faces, {} photos", "лиц {}, фото {}"),
    ("people: {}/{} photos, {} errors — {}", "лица: {}/{} снимков, ошибок {} — {}"),
    ("CLIP ({}): {}computed {}/{}, skipped {}, errors {}, {} s, model {}", "CLIP ({}): {}посчитано {}/{}, пропущено {}, ошибок {}, за {} с, модель {}"),
    ("tags ({}): recomputed {}/{}, {} s", "теги ({}): пересчитано {}/{}, за {} с"),
    ("model {}: {} files, {}", "модель {}: файлов {}, {}"),
    (" (did not fit: {})", " (не подошли: {})"),
    ("loading the CLIP model…", "загрузка модели CLIP…"),
    ("CLIP: {}/{} files, {} errors — {}", "CLIP: {}/{} файлов, ошибок {} — {}"),
    ("clusters: {} over {} photos, {} s → {}", "кластеров: {} на {} фото, за {} с → {}"),
    // --- M15.7: the labelled tag check -----------------------------------------
    ("no labels yet: fill in {} and run again", "разметки нет: заполните {} и повторите"),
    ("rows in the labels: {} · labelled {} · “other” {} · skipped {} · not labelled {} · missing from the index {}", "строк в разметке: {} · размечено {} · «другое» {} · пропущено {} · не размечено {} · нет в индексе {}"),
    ("a dictionary label fits {} % of the shots; {} of them allow a second label", "словарь покрывает {} % снимков; у {} допустима не одна метка"),
    ("top-1: {} of {} = {} % · top-3: {} of {} = {} %", "top-1: {} из {} = {} % · top-3: {} из {} = {} %"),
    ("confident tag: {} shots, accuracy {} %; confidently wrong (“other”) {}", "уверенный тег: {} снимков, точность {} %; уверенно мимо («другое») {}"),
    ("furniture: at {} % found {} of {} (threshold {})", "мебель: при {} % найдено {} из {} (порог {})"),
    ("check {} · model {}", "проверка {} · модель {}"),
    ("a folder is needed: photocat eval --folder DIR --out DIR", "нужен каталог: photocat eval --folder DIR --out DIR"),
    ("no shots with tags in {}: index the folder and compute the tags", "в {} нет снимков с тегами: проиндексируйте каталог и посчитайте теги"),
    ("sample: {} shots of {} eligible in {} · labels: {} · guesses: {} · sheets: {}", "выборка: {} снимков из {} годных в {} · метки: {} · подсказки: {} · листов: {}"),
    ("fill the label column in {} (other / skip / labels joined by |) and run again with --labels", "заполните столбец label в {} (other / skip / метки через |) и повторите с --labels"),
    ("model {} · {}", "модель {} · {}"),
    ("# CLIP clusters (M3)\n\n", "# Кластеры CLIP (M3)\n\n"),
    ("Model `{}`, files with embeddings: {}, clusters: {}, k={}.", "Модель `{}`, файлов с эмбеддингами: {}, кластеров: {}, k={}."),
    ("A report for the owner: 12 examples per cluster.\n", "Отчёт для просмотра владельцем: 12 примеров на кластер.\n"),
    ("## Cluster {} — {} photos", "## Кластер {} — {} фото"),
    ("… and {} more", "… и ещё {}"),
    ("comparing", "сверка"),
    ("checking", "проверка"),
    ("manifest", "слепок"),
    ("{}/{} files, {} errors — {}", "{}/{} файлов, ошибок {} — {}"),
    ("comparison: {}", "сверка: {}"),
    ("     with: {}", "     с: {}"),
    ("files: A {}, B {}; identical content {}; sha256 checked {} files ({})", "файлов: A {}, B {}; совпало по содержимому {}; sha256 проверено {} файлов ({})"),
    ("size differs: {}", "размер отличается: {}"),
    ("size differs", "размер отличается"),
    ("content differs: {}", "содержимое отличается: {}"),
    ("content differs", "содержимое отличается"),
    ("only in A: {}", "только в A: {}"),
    ("only in A", "только в A"),
    ("only in B: {}", "только в B: {}"),
    ("only in B", "только в B"),
    ("scan errors: {}", "ошибок обхода: {}"),
    ("read errors: {}", "ошибок чтения: {}"),
    ("read errors", "ошибки чтения"),
    ("not checked because of the stop: {}", "не проверено из-за отмены: {}"),
    ("skipped (symlinks/special): A {}, B {}", "пропущено (симлинки/особые): A {}, B {}"),
    ("skipped (symlinks/special): {}", "пропущено (симлинки/особые): {}"),
    ("verdict: {} ({} s)", "вердикт: {} (за {} с)"),
    ("differences found", "найдены расхождения"),
    ("the folder does not match the manifest", "каталог расходится со слепком"),
    ("manifest check: {}", "проверка слепка: {}"),
    ("            folder: {}", "           каталог: {}"),
    ("matched: {}, changed: {}, missing from the folder: {}, missing from the manifest: {}", "совпало: {}, изменено: {}, нет в каталоге: {}, нет в слепке: {}"),
    ("missing from the folder", "нет в каталоге"),
    ("missing from the manifest", "нет в слепке"),
    ("changed", "изменено"),
    ("  … {} more (show all)", "  … ещё {} (показать все)"),
    ("manifest {}: {} files ({}), skipped {}, errors {}, not checked {}, {} s", "слепок {}: {} файлов ({}), пропущено {}, ошибок {}, не проверено {}, за {} с"),
    ("cancelled: ", "отменено: "),
    ("not written: ", "не записан: "),
    ("a folder is needed: photocat verify --manifest FILE DIR", "нужен каталог: photocat verify --manifest FILE DIR"),
    ("two folders are needed: photocat verify A B [--jobs N] [--all]", "нужны два каталога: photocat verify A B [--jobs N] [--all]"),
    ("by day", "по дням"),
    ("by month", "по месяцам"),
    ("by event (day + place)", "по событиям (день + место)"),
    ("showcase: {} → {}", "витрина: {} → {}"),
    ("files with a date: {}, without a date (not in the plan): {}, marked spare and left out: {}", "файлов с датой: {}, без даты (не попадут в план): {}, помечено лишними и не включено: {}"),
    ("showcase folders: {}", "каталогов витрины: {}"),
    ("examples:", "примеры:"),
    ("this is a plan (dry-run). Add --apply to create links/copies in {}", "это план (dry-run). Добавьте --apply, чтобы создать ссылки/копии в {}"),
    ("created: {}, errors: {}", "создано: {}, ошибок: {}"),
    ("a destination folder is needed: organize --out DIR [--apply] [--by day|month|event]", "нужен каталог назначения: organize --out DIR [--apply] [--by day|month|event]"),
    ("--by: expected day, month or event, got “{}”", "--by: ожидается day, month или event, получено «{}»"),
    ("album export: {} → {}", "выгрузка альбома: {} → {}"),
    ("folders {} · files {} · {}; in the trash and not exported: {}; names with a collision: {}; paths too long: {}", "каталогов {} · файлов {} · {}; в корзине и не выгружаются: {}; имён с коллизией: {}; слишком длинных путей: {}"),
    ("; empty folders: {}", "; пустых каталогов: {}"),
    ("; those files are skipped", "; такие файлы пропущены"),
    ("this is a plan (dry-run). Add --apply to copy the files (not links).", "это план (dry-run). Добавьте --apply, чтобы скопировать файлы (не ссылки)."),
    ("export: {}/{} files, {} errors", "выгрузка: {}/{} файлов, ошибок {}"),
    ("exported {} files · {}; {} already exported skipped ({} stale order in the target); {} renamed because of a collision; {} folders created; {} errors", "выгружено {} файлов · {}; пропущено уже выгруженных {} (порядок в цели устарел {}); переименовано из-за коллизии {}; каталогов создано {}; ошибок {}"),
    ("; stopped", "; остановлено"),
    ("an album number is needed: export --album N --out DIR [--name TEMPLATE] [--apply]", "нужен номер альбома: export --album N --out DIR [--name ШАБЛОН] [--apply]"),
    ("a destination folder is needed: export --album N --out DIR [--apply]", "нужен каталог назначения: export --album N --out DIR [--apply]"),
    ("model folder: {}", "папка моделей: {}"),
    ("limit: {} MiB", "лимит: {} МиБ"),
    ("the model is in order: {}", "модель в порядке: {}"),
    ("unknown models subcommand: {} (models list|check|download)", "неизвестная подкоманда models: {} (models list|check|download)"),
    ("no such model: {} (see models list)", "нет такой модели: {} (см. models list)"),
    ("no such interface language: {} (en, ru)", "нет такого языка интерфейса: {} (en, ru)"),
    ("not saved: {}", "не сохранён: {}"),
    ("model: {}", "модель: {}"),
    ("threads: {}", "потоков: {}"),
    ("duplicate threshold: {}", "порог дублей: {}"),
    ("tag: confident ≥ {}, margin {}", "тег: уверенный ≥ {}, отрыв {}"),
    ("tag filter: threshold {}% (percentile)", "фильтр по тегу: порог {}% (процентиль)"),
    ("OCR languages: {}", "языки OCR: {}"),
    ("interface language: {}", "язык интерфейса: {}"),
    ("face threshold: {}", "порог лиц: {}"),
    ("external programs (empty in the settings — looked up in PATH; without a program only its own work is off):", "внешние программы (пусто в настройках — ищутся в PATH; без программы отключается только её работа):"),
    ("does not work: {}", "не работает: {}"),
    ("not found: {} ({})", "не найдена: {} ({})"),
    ("why: {}; without it: {}", "зачем: {}; без неё: {}"),
    ("OCR languages: {} — present", "языки OCR: {} — на месте"),
    ("OCR languages: {} — missing {}; install the tesseract language packs for them", "языки OCR: {} — нет {}; установите языковые пакеты tesseract для них"),
    ("  available: {}", "  доступны: {}"),
    ("OCR languages: cannot check — tesseract not found", "языки OCR: не проверить — tesseract не найден"),
    ("machine: {} cores · {} RAM · {} available", "машина: {} ядер · {} ОЗУ · {} свободно"),
    (
        "window: {} (as the window last opened)",
        "окно: {} (как окно открывалось в прошлый раз)",
    ),
    ("budget: {} · {} RAM (80 % of the cores and of the available RAM, or the settings, whichever is lower)", "бюджет: {} · {} ОЗУ (80 % ядер и свободной ОЗУ или настройки — что меньше)"),
    ("CLIP model: {} · {} · {}", "модель CLIP: {} · {} · {}"),
    ("not downloaded — semantic search and tags are unavailable", "не скачана — смысловой поиск и теги недоступны"),
    ("face model: {} · {} · {}", "модель лиц: {} · {} · {}"),
    ("people: {} on {} photos, {} groups, {} of {} still without faces", "лица: {} на {} снимках, групп {}, ещё без лиц {} из {}"),
    ("DB: {} · {} · {} files, {} with text ({} characters)", "БД: {} · {} · файлов {}, с текстом {} (знаков {})"),
    ("unknown subcommand: {}", "неизвестная подкоманда: {}"),
    ("no albums yet — create one: photocat albums new --name \"Summer 2024\"", "альбомов нет — создайте: photocat albums new --name \"Дача 2024\""),
    (" · {} in the trash", " · в корзине {}"),
    ("{} files · {} subalbums · {}{}", "файлов {} · подальбомов {} · {}{}"),
    ("a name is needed: photocat albums new --name \"Summer 2024\" [--parent ID]", "нужно имя: photocat albums new --name \"Дача 2024\" [--parent ID]"),
    ("album created: {} (id {})", "альбом создан: {} (id {})"),
    ("a name is needed: photocat albums rename --id N --name NAME", "нужно имя: photocat albums rename --id N --name ИМЯ"),
    ("album renamed: {}", "альбом переименован: {}"),
    ("a parent is needed: photocat albums move --id N --parent ID [--position K]", "нужен родитель: photocat albums move --id N --parent ID [--position K]"),
    ("album moved: {}", "альбом перемещён: {}"),
    ("paths are needed: photocat albums {} --id N PATH...", "нужны пути: photocat albums {} --id N PATH..."),
    ("album “{}”: {} added, {} already there, {} files", "альбом «{}»: добавлено {}, уже было {}, файлов {}"),
    ("album “{}”: {} removed, {} left", "альбом «{}»: убрано {}, осталось {}"),
    ("will be deleted: {} — {} albums, {} file rows; the files stay on disk. Repeat with --yes.", "будет удалено: {} — альбомов {}, строк файлов {}; файлы на диске останутся. Повторите с --yes."),
    ("deleted {} albums, {} file rows; the files on disk are untouched", "удалено альбомов {}, строк файлов {}; файлы на диске не тронуты"),
    ("  subalbum {} · {} files · {}", "  подальбом {} · файлов {} · {}"),
    ("subalbum {} · {} files · {}", "подальбом {} · файлов {} · {}"),
    ("  [in the app trash]", "  [в корзине приложения]"),
    ("unknown albums command: {} (list [--tree] | new | rename | move | add | remove | delete | show)", "неизвестная команда albums: {} (list [--tree] | new | rename | move | add | remove | delete | show)"),
    ("an album number is needed: --id N", "нужен номер альбома: --id N"),
    ("model dictionary {} — {} tags", "словарь модели {} — {} тегов"),
    ("ok", "ок"),
    ("off", "выкл"),
    (", threshold {}%", ", порог {}%"),
    ("{} files · {} prompts", "файлов {} · промптов {}"),
    ("--add: an empty label is not allowed", "--add: нужна непустая метка"),
    ("the tag “{}” is already in the dictionary", "тег «{}» уже есть в словаре"),
    ("--add: at least one --prompt “a photo of …” is needed", "--add: нужен хотя бы один --prompt «фотография …»"),
    ("tag “{}” added (id {}) — recompute the weights: photocat embed --retag", "тег «{}» добавлен (id {}) — пересчитайте веса: photocat embed --retag"),
    ("tag “{}” {}", "тег «{}» {}"),
    ("enabled", "включён"),
    ("disabled", "выключен"),
    ("tag “{}” removed from the dictionary — the weights go away after photocat embed --retag", "тег «{}» убран из словаря — веса исчезнут после photocat embed --retag"),
    ("dictionary exported: {} ({} tags)", "словарь выгружен: {} ({} тегов)"),
    ("dictionary loaded: {} tags — recompute the weights: photocat embed --retag", "словарь загружен: {} тегов — пересчитайте веса: photocat embed --retag"),
    ("dictionary restored to the default ({} tags) — photocat embed --retag", "словарь возвращён к стандартному ({} тегов) — photocat embed --retag"),
    ("a query is needed: photocat search \"cake\"", "нужен запрос: photocat search \"торт\""),
    ("text on photos, query “{}”: {} files in {} ms", "текст на фото, запрос «{}»: файлов {} за {} мс"),
    ("query “{}”: {} results in {} ms", "запрос «{}»: результатов {} за {} мс"),
    ("repeat {}: {} ms", "повтор {}: {} мс"),
    ("on average: {} ms", "в среднем: {} мс"),
    // --- M23: the modules converted to the English source -----------------------
    ("to the OS trash: {}, errors {}, {}", "в системную корзину: {}, ошибок {}, {}"),
    ("not a single file was moved: {}", "ни один файл не перенесён: {}"),
    ("trash: moving to the OS trash…", "корзина: переношу в системную корзину…"),
    ("trash: done", "корзина: готово"),
    ("the walk over the folder is done", "обход каталога завершён"),
    ("done", "готово"),
    ("error {}: {}", "ошибка {}: {}"),
    ("the writing thread died", "поток записи упал"),
    ("does not decode {}: {}", "не декодируется {}: {}"),
    ("a video without a preview {}: {}", "видео без превью {}: {}"),
    (
        "tesseract does not start ({}) — install tesseract and the language packs ({}) or give its path in the settings; the rest works without it",
        "tesseract не запускается ({}) — установите tesseract и языковые пакеты ({}) или укажите путь в настройках; остальной функционал работает без него",
    ),

    (
        "downloading the face weights needs an explicit consent (the checkbox in the settings or --yes)",
        "скачивание весов лиц требует явного согласия (галочка в «Настройках» или --yes)",
    ),
    (
        "the face model {} is bigger than the limit of {} MiB — raise the limit in the settings",
        "модель лиц {} больше лимита {} МиБ — поднимите лимит в «Настройках»",
    ),
    ("faces: model {}, threads {}", "лица: моделей {}, потоков {}"),
    ("faces: stopped", "лица: остановлено"),
    ("faces: clusters", "лица: кластеры"),
    ("the face write thread died", "поток записи лиц упал"),
    ("faces {}: {}", "лица {}: {}"),

    ("walking both folders", "обход двух каталогов"),
    ("the comparison is done", "сверка завершена"),
    ("sha256 over the matching sizes", "sha256 по совпавшим размерам"),
    ("walking the folder", "обход каталога"),
    ("sha256 of every file", "sha256 всех файлов"),
    ("the manifest is ready", "слепок готов"),
    ("sha256 against the manifest", "sha256 по слепку"),
    ("the manifest check is done", "проверка слепка завершена"),

    ("exporting the album", "выгрузка альбома"),

    ("CLIP: everything is computed already", "CLIP: всё уже посчитано"),
    ("CLIP: done", "CLIP: готово"),
    ("CLIP: recomputing the tags without the photos…", "CLIP: пересчёт тегов без фото…"),
    ("CLIP: the tags are recomputed", "CLIP: теги пересчитаны"),
    (
        "downloading a model needs the owner's explicit consent",
        "скачивание модели требует явного согласия владельца",
    ),
    ("the model is downloaded", "модель скачана"),
    ("CLIP: dropped {} old vectors — computing them anew", "CLIP: сброшено {} старых векторов — считаю заново"),
    (
        "CLIP: embeddings, {} tags in the dictionary…",
        "CLIP: эмбеддинги, тегов в словаре {}…",
    ),
    ("CLIP: the batch failed ({}), one by one", "CLIP: пакет не прошёл ({}), по одному"),
    ("CLIP: cannot decode {}: {}", "CLIP: не декодировать {}: {}"),
    ("model {}: preparing", "модель {}: подготовка"),
    ("model {}: {}", "модель {}: {}"),

    ("New album", "Новый альбом"),
    ("New sub-album", "Новый подальбом"),
    ("Rename the album", "Переименовать альбом"),
    ("Move the album", "Переместить альбом"),
    ("Delete the album?", "Удалить альбом?"),
    ("remove the filter", "снять фильтр"),
    ("Album “{name}”", "Альбом «{name}»"),
    ("picked {} · {size}", "выбрано {} · {size}"),
    ("· {files} files · {}", "· файлов {files} · {}"),
    ("collapse the sub-albums", "свернуть подальбомы"),
    ("expand the sub-albums", "раскрыть подальбомы"),
    ("open the album; the cover shows its first photos in order", "открыть альбом; обложка показывает его первые снимки по порядку"),
    ("open the album", "открыть альбом"),
    ("{} · {} · {} — open the album", "{} · {} · {} — открыть альбом"),
    ("{} files", "файлов {}"),
    ("photocat — a media archive cataloguer", "photocat — каталог медиаархива"),
    ("{} files in the index, {}", "в индексе {} файлов, {}"),
    ("index read error: {e}", "ошибка чтения индекса: {e}"),
    ("albums not read: {e}", "альбомы не прочитаны: {e}"),
    ("album “{path}”: {files} files{} — album order", "альбом «{path}»: файлов {files}{} — порядок альбома"),
    (", {} in the trash", ", в корзине {}"),
    ("the album is not open: {e}", "альбом не открыт: {e}"),
    ("pick an album in the tree first", "сначала выберите альбом в дереве"),
    ("Will be deleted: {}", "Будет удалено: {}"),
    (
        "The album rows are removed; the files stay on disk.",
        "Строки альбома удаляются; файлы остаются на диске.",
    ),
    ("album created: {}", "альбом создан: {}"),
    ("no album picked", "альбом не выбран"),
    ("{} albums deleted; the files on disk are untouched", "удалено альбомов {}; файлы на диске не тронуты"),
    ("the album is not changed: {e}", "альбом не изменён: {e}"),
    ("give the target folder — it must exist already", "укажите каталог назначения — он должен уже существовать"),
    ("build the plan first", "сначала постройте план"),
    ("the album export runs in the background", "выгрузка альбома идёт в фоне"),
    ("the manifest file exists already: {}. Press “Overwrite the manifest” to replace it whole, or “Cancel”.", "файл слепка уже есть: {}. Нажмите «Перезаписать слепок», чтобы заменить его целиком, или «Отмена»."),
    ("/home/…/Photos from the phone", "/home/…/Фотографии с телефона"),
    ("/mnt/backup/Photos from the phone", "/mnt/backup/Фотографии с телефона"),
    ("<cache>/photocat/manifest.sha256", "<кэш>/photocat/manifest.sha256"),
    ("the last pass: {when} · {outcome}", "последний проход: {when} · {outcome}"),
    ("there is no album", "альбома нет"),
    ("nothing is picked", "ничего не выбрано"),
    ("{} added to the album, {} were there already; {} files now", "в альбом добавлено {}, уже было {}; теперь файлов {}"),
    ("there is nothing to remove from the album", "в альбоме нечего убирать"),
    ("{} removed from the album; {} left", "из альбома убрано {}; осталось {}"),
    ("pick a photo in the grid first", "сначала выберите снимок в сетке"),
    ("the album order is changed", "порядок в альбоме изменён"),
    ("the file is at the edge already", "файл уже на краю"),
    ("Root", "Корень"),
    ("A new parent. Own sub-albums are unavailable in the list — otherwise there would be a cycle.", "Новый родитель. Свои подальбомы в списке недоступны — иначе получился бы цикл."),
    ("The album name: up to 80 characters, unique among siblings regardless of case.", "Имя альбома: до 80 символов, уникально среди соседей без учёта регистра."),
    ("Dacha 2024, May, For printing", "Дача 2024, Май, На печать"),
    ("Create", "Создать"),
    ("Save", "Сохранить"),
    ("Move", "Переместить"),
    ("Delete the album", "Удалить альбом"),
    ("export: {d}/{t}", "выгрузка: {d}/{t}"),
    ("exporting…", "выгрузка…"),
    ("Export the album to disk", "Выгрузить альбом на диск"),
    ("Album “{title}”", "Альбом «{title}»"),
    ("File copies: the structure and the order repeat the album. The originals and the archive folder do not change; nothing in the target is overwritten or deleted.", "Копии файлов: структура и порядок повторяют альбом. Оригиналы и каталог архива не меняются; в цели ничего не перезаписывается и не удаляется."),
    ("Folder:", "Каталог:"),
    ("not picked yet", "ещё не выбран"),
    ("Choose the folder…", "Выбрать каталог…"),
    ("Choose this folder", "Выбрать этот каталог"),
    ("The folder to export into", "Каталог для выгрузки"),
    ("File name:", "Имя файла:"),
    ("Placeholders: {n} {date} {time} {camera} {tag} {orig} {ext} {hash8}. {n} is the position in the album; sub-album folders carry no numbers.", "Подстановки: {n} {date} {time} {camera} {tag} {orig} {ext} {hash8}. {n} — позиция в альбоме; каталоги подальбомов без номеров."),
    ("Show the plan", "Показать план"),
    ("Export {} files", "Выгрузить {} файлов"),
    ("copies, not links; a repeated pass duplicates nothing", "копии, не ссылки; повторный прогон ничего не дублирует"),
    ("the export report is copied to the clipboard", "отчёт выгрузки скопирован в буфер обмена"),
    ("Will be moved to the OS trash.", "Будет перенесено в системную корзину ОС."),
    ("trash: moving {} files to the OS trash…", "корзина: переношу {} файлов в системную корзину…"),
    (" MiB", " МиБ"),
    ("above the threshold: {} of {} files with tags; the percentile is counted per tag", "выше порога: {} из {} файлов с тегами; процентиль считается отдельно по каждому тегу"),
    ("dictionary: “{}” saved", "словарь: «{}» сохранён"),
    ("the dictionary is not saved: {e}", "словарь не сохранён: {e}"),
    ("the tag “{label}” is in the dictionary already", "тег «{label}» уже есть в словаре"),
    ("the tag “{}” is added — press “Recompute the tags”", "тег «{}» добавлен — нажмите «Пересчитать теги»"),
    ("the dictionary is loaded: {} tags — press “Recompute the tags”", "словарь загружен: {} тегов — нажмите «Пересчитать теги»"),
    ("the filters are reset", "фильтры сброшены"),
    ("search by the content of the photos", "поиск по содержимому снимков"),
    ("search the recognized text", "поиск по распознанному тексту"),
    ("{} files · {} with EXIF · synced", "{} файлов · {} с EXIF · синхронизировано"),
    ("manifest {manifest} · the last pass {date} · the term is over", "слепок {manifest} · прошлый проход {date} · срок вышел"),
    ("manifest {manifest} · there has been no pass yet", "слепок {manifest} · прохода ещё не было"),
    ("Picked", "Выбрано"),
    ("Similarity threshold: {} bits out of 64", "Порог похожести: {} бит из 64"),
    ("{} groups, {} duplicates, in {:.1} s", "групп: {}, дублей на {}, за {:.1} с"),
    ("{} in the groups, {} marked spare, {} will be freed", "в группах {}, помечено лишними {}, освободится {}"),
    ("the plan is written: {} ({} rows)", "план записан: {} (строк {})"),
    ("the sharpness is not computed for {} photos — index the folder", "резкость не посчитана у {} снимков — проиндексируйте каталог"),
    ("{} faces in {} photos, {} groups", "лиц: {} на {} снимках, групп: {}"),
    ("{} of {} photos have no faces yet", "ещё без лиц: {} из {} снимков"),
    ("run CLIP locally over the previews: {} approximate categories; look for the thing you need with a word search; nothing is sent anywhere", "локально прогнать CLIP по превью: {} приблизительных категорий; нужный предмет ищите смысловым поиском словами; ничего не отправляется"),
    ("a free word search understands any words, not only the {} tags", "свободный смысловой поиск понимает любые слова, не только {} тегов"),
    ("with text: {} of {} photos", "с текстом: {} из {} снимков"),
    ("{} candidates, {} left", "кандидатов: {}, осталось {}"),
    ("the photo is open in the calendar: {}", "снимок открыт в календаре: {}"),
    ("the photo has no date — it is open in all files, selected", "у снимка нет даты — открыт в общих файлах с выделением"),
    ("downloading a model: weights only, no user data", "скачивание модели: только веса, без пользовательских данных"),
    ("the view changed", "изменился вид"),
    ("the folder and date filter changed", "изменился фильтр по пути/дате"),
    ("the photo and video filter changed", "изменился фильтр фото/видео"),
    ("the tag filter changed", "изменился фильтр по тегу"),
    ("the search changed", "изменился поиск"),
    ("the album was closed", "закрыт альбом"),
    ("another album was opened", "открыт другой альбом"),
    ("the grid of the album changed", "изменился состав сетки альбома"),
    ("the order changed", "изменился порядок"),
    ("the selection is cleared: {}", "выделение снято: {}"),
    ("the selection is cleared", "выделение снято"),
    ("picked {} · {}", "выбрано {} · {}"),
    ("few tags ({} files) — the percentile is noisy, the raw threshold {:.2} is used", "мало тегов ({} файлов) — процентиль шумный, берётся сырой порог {:.2}"),
    ("CLIP: computing the embeddings and the tags…", "CLIP: считаю эмбеддинги и теги…"),
    ("the selected photo", "выбранного снимка"),
    ("OCR: recognizing the text of {}…", "OCR: распознаю текст с {}…"),
    ("OCR: a batch pass over {} candidates…", "OCR: пакетный проход по {} кандидатам…"),
    ("text search “{q}”: {} files in {} ms", "поиск по тексту «{q}»: файлов {} за {} мс"),
    ("the text search failed: {e}", "поиск по тексту не удался: {e}"),
    ("the word search is unavailable: the model is not downloaded (see the Settings)", "смысловой поиск недоступен: модель не скачана (см. «Настройки»)"),
    ("word search “{q}”: {} files in {} ms", "смысловой поиск «{q}»: {} файлов за {} мс"),
    ("the search failed: {e}", "поиск не удался: {e}"),
    ("CLIP: loading the model for the query “{q}”…", "CLIP: загружаю модель для запроса «{q}»…"),
    ("faces: {} models, the threshold {:.2}…", "лица: моделей {}, порог {threshold:.2}…"),
    ("give a folder in the top bar or add one with the “Folders” button", "укажите каталог в верхней панели или добавьте его кнопкой «Каталоги»"),
    ("not a folder: {}", "не каталог: {}"),
    ("indexing {}…", "индексация {}…"),
    ("indexing {} folders…", "индексация {} каталогов…"),
    (" (skipped: {})", " (пропущено: {})"),
    (" (switched off: {})", " (выключено: {})"),
    (
        "every folder is switched off: {} — switch one on in the folder list",
        "все каталоги выключены: {} — включите один в списке каталогов",
    ),
    ("indexing {}: {e}", "индексация {}: {e}"),
    ("remove the tag from this photo; the original does not change", "убрать тег у этого фото; оригинал не меняется"),
    ("the indexing failed: {e}", "индексация не удалась: {e}"),
    ("CLIP is not computed: {e}", "CLIP не посчитан: {e}"),
    ("the tags are not recomputed: {e}", "теги не пересчитаны: {e}"),
    ("word search: {} files in {} ms", "смысловой поиск: {} файлов за {} мс"),
    ("the model is not downloaded: {e}", "модель не скачана: {e}"),
    ("the text is recognized: {} characters", "текст распознан: знаков {}"),
    ("no text is found on this photo", "на этом снимке текста не найдено"),
    ("the text is not recognized: {e:#}", "текст не распознан: {e:#}"),
    ("the export was interrupted without a report", "выгрузка прервана без отчёта"),
    ("the check was interrupted without a report", "проверка прервана без отчёта"),
    ("{} of {} files", "файлов {} из {}"),
    ("Album “{}”", "Альбом «{}»"),
    ("{}, {} spare", "{}, зря {}"),
    ("{} faces in {} photos", "лиц {} на {} снимках"),
    ("{} files, {}", "файлов {}, {}"),
    ("no photos with the tag “{tag}” above the threshold {}% ({:.2}) — lower the threshold slider in the left panel", "нет снимков с тегом «{tag}» выше порога {}% ({tag_filter_raw:.2}) — опустите ползунок порога в левой панели"),
    ("Reset the filter", "Сбросить фильтр"),
    ("+ New album", "+ Новый альбом"),
    ("An album is a set of photos with an order and sub-albums. Data only: the files on disk do not change.", "Альбом — это набор снимков с порядком и подальбомами. Только данные: файлы на диске не меняются."),
    ("Pick an album in the tree or create a new one. Inside are the sub-albums and the photos in the order they will lie on disk.", "Выберите альбом в дереве или создайте новый. Внутри — подальбомы и снимки в том порядке, в котором они лягут на диск."),
    ("Create the first album with “+ New album”: inside are the sub-albums and the photos in the order they will lie on disk.", "Создайте первый альбом кнопкой «+ Новый альбом»: внутри — подальбомы и снимки в том порядке, в котором они лягут на диск."),
    ("+ Sub-album", "+ Подальбом"),
    ("Rename", "Переименовать"),
    ("Move to…", "Переместить в…"),
    ("move the album up among its siblings", "поднять альбом среди соседей"),
    ("Down", "Ниже"),
    ("move the album down among its siblings", "опустить альбом среди соседей"),
    ("delete the rows of the album and its sub-albums; the files on disk stay", "удалить строки альбома и подальбомов; файлы на диске останутся"),
    ("Sub-albums", "Подальбомы"),
    ("In the album", "В альбоме"),
    ("the photos of this album in its order", "снимки этого альбома в его порядке"),
    ("a temporary look at the whole archive: pick photos and press “Add the picked ones”", "временный взгляд на весь архив: выберите снимки и нажмите «Добавить выбранные»"),
    ("Add the picked ones ({picked_now})", "Добавить выбранные ({picked_now})"),
    ("add the marked photos to the end of the album; a repeat does not duplicate rows", "добавить отмеченные снимки в конец альбома; повтор не плодит строк"),
    ("Remove from the album ({in_album})", "Убрать из альбома ({in_album})"),
    ("the album rows go away; the files on disk do not change", "строки альбома уйдут; файлы на диске не меняются"),
    ("File up", "Файл выше"),
    ("move the selected photo up in the album order", "сдвинуть выбранный снимок вверх в порядке альбома"),
    ("File down", "Файл ниже"),
    ("move the selected photo down in the album order", "сдвинуть выбранный снимок вниз в порядке альбома"),
    ("Export to disk…", "Выгрузить на диск…"),
    ("file copies into a folder: the structure and order as in the album; nothing in the target is overwritten", "копии файлов в каталог: структура и порядок как в альбоме; в цели ничего не перезаписывается"),
    ("A temporary look: the grid shows the whole archive. Pick photos and press “Add the picked ones”.", "Временный взгляд: сетка показывает весь архив. Выделите снимки и нажмите «Добавить выбранные»."),
    ("The archive has no photos under the current filter.", "В архиве нет снимков под текущим фильтром."),
    ("The album has no files yet — switch to “All files”, pick photos and press “Add the picked ones”.", "В альбоме пока нет файлов — переключитесь на «Все файлы», выберите снимки и нажмите «Добавить выбранные»."),
    ("Every file of the album is in the app trash — restore them or remove the rows.", "Все файлы альбома в корзине приложения — верните их или уберите строки."),
    ("#{} — {} · {} files · {} spare", "#{} — {} · файлов {} · зря {}"),
    ("{}: keep {name} — {}", "{}: оставить {name} — {}"),
    ("{} — {} files, {}", "{} — {} файлов, {}"),
    ("No date — {} files", "Без даты — {} файлов"),
    ("photos: {}", "снимков: {}"),
    ("file", "файл"),
    ("kept {name}, {} marked spare", "оставлен {name}, помечено лишними {}"),
    ("the group is named: “{label}”", "группа подписана: «{label}»"),
    ("{} faces are gathered into a new group; give it a name", "{} лиц собраны в новую группу; дайте ей имя"),
    ("{} faces are assigned to the group “{}”", "{} лиц назначены группе «{}»"),
    ("{} selected · {}", "выбрано {} · {}"),
    ("{} · {}{} · {} sub-albums · {}", "{} · {}{} · {} подальбомов · {}"),
    ("{} in the index, {}", "в индексе {}, {}"),
    ("{}, {} · {} in the trash", "{}, {} · в корзине {}"),
    ("{} this month, {}", "{}, за месяц {}"),
    ("album “{}”: {}{} — album order", "альбом «{}»: {}{} — порядок альбома"),
    ("faces: {} models, the threshold {}…", "лица: моделей {}, порог {}…"),
    ("indexing {}: {}", "индексация {}: {}"),
    ("export: {}/{}", "выгрузка: {}/{}"),
    ("manifest {} · the last pass {} · due {} days ago", "слепок {} · прошлый проход {} · срок вышел {} дн. назад"),
    ("{} · {} files{} · {} sub-albums · {}", "{} · {} файлов{} · {} подальбомов · {}"),

    ("Add the picked ones ({})", "Добавить выбранные ({})"),
    ("CLIP is not computed: {}", "CLIP не посчитан: {}"),
    ("CLIP: loading the model for the query “{}”…", "CLIP: загружаю модель для запроса «{}»…"),
    ("Remove from the album ({})", "Убрать из альбома ({})"),
    ("albums not read: {}", "альбомы не прочитаны: {}"),
    ("few tags ({} files) — the percentile is noisy, the raw threshold {} is used", "мало тегов ({} файлов) — процентиль шумный, берётся сырой порог {}"),
    ("index read error: {}", "ошибка чтения индекса: {}"),
    ("kept {}, {} marked spare", "оставлен {}, помечено лишними {}"),
    ("manifest {} · the last pass {} · the term is over", "слепок {} · прошлый проход {} · срок вышел"),
    ("manifest {} · there has been no pass yet", "слепок {} · прохода ещё не было"),
    ("text search “{}”: {} files in {} ms", "поиск по тексту «{}»: файлов {} за {} мс"),
    ("the album is not changed: {}", "альбом не изменён: {}"),
    ("the album is not open: {}", "альбом не открыт: {}"),
    ("the dictionary is not saved: {}", "словарь не сохранён: {}"),
    ("the group is named: “{}”", "группа подписана: «{}»"),
    ("the indexing failed: {}", "индексация не удалась: {}"),
    ("the last pass: {} · {}", "последний проход: {} · {}"),
    ("the model is not downloaded: {}", "модель не скачана: {}"),
    ("the search failed: {}", "поиск не удался: {}"),
    ("the tag “{}” is in the dictionary already", "тег «{}» уже есть в словаре"),
    ("the tags are not recomputed: {}", "теги не пересчитаны: {}"),
    ("the text is not recognized: {}", "текст не распознан: {}"),
    ("the text search failed: {}", "поиск по тексту не удался: {}"),
    ("word search “{}”: {} files in {} ms", "смысловой поиск «{}»: {} файлов за {} мс"),
    ("{}, {} duplicates, in {} s", "{}, дублей на {}, за {} с"),
    ("{}, {} s", "{}, {} с"),
    ("{}: keep {} — {}", "{}: оставить {} — {}"),

];
