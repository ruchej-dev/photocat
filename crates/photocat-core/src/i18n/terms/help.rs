//! The help card and the tour of the key functions (M41): the words of the reference a person
//! opens when the window is new, not the words of a screen they work in every day.

/// The words of this area, English source → Russian text.
pub const TERMS: &[(&str, &str)] = &[
    // --- the card -----------------------------------------------------------------
    ("Help", "Справка"),
    ("Help topics", "Разделы справки"),
    ("Help and the tour", "Справка и тур"),
    (
        "Read a section, or let the tour point at the controls in the window itself.",
        "Прочитайте раздел — или пройдите тур: он покажет сами элементы управления в окне.",
    ),
    ("Take the tour", "Пройти тур"),
    (
        "The tour is over — Help opens it again.",
        "Тур закончен — «Справка» откроет его снова.",
    ),
    ("Getting started", "Начало работы"),
    ("The views", "Экраны"),
    ("Search and filters", "Поиск и фильтры"),
    ("Tags and the AI model", "Теги и модель ИИ"),
    ("People and faces", "Люди и лица"),
    ("Albums and export", "Альбомы и выгрузка"),
    ("Integrity and the archive", "Целостность и архив"),
    ("Keyboard and pointer", "Клавиши и мышь"),
    ("Privacy and the network", "Приватность и сеть"),

    // --- getting started -----------------------------------------------------------
    (
        "Connect a folder with the “+” of the working catalog, then press “Re-index” in its menu. The pass reads only new and changed files.",
        "Подключите папку кнопкой «+» в блоке рабочего каталога, затем нажмите «Переиндексировать» в его меню. Проход читает только новые и изменившиеся файлы.",
    ),
    (
        "The left panel is the map: the seven views, the path/date field and the filters. The right panel is the card of the selected file.",
        "Левая панель — карта приложения: семь экранов, поле пути и даты, фильтры. Правая панель — карточка выбранного файла.",
    ),
    (
        "Double-click a tile to open the full screen; the wheel zooms the frame, Esc returns to the grid.",
        "Двойной щелчок по плитке открывает полный экран; колесо мыши приближает кадр, Esc возвращает к сетке.",
    ),
    (
        "The originals are never modified. The app writes to its cache only; the one action that touches a file is “Empty the trash”, and it moves the file to the OS trash after a confirmation.",
        "Оригиналы не меняются никогда. Приложение пишет только в свой кэш; единственное действие, которое трогает файл, — «Очистить корзину»: файл уходит в системную корзину после подтверждения.",
    ),

    // --- the views ---------------------------------------------------------------
    (
        "“All files” shows the whole index by months. A click on a month heading, a year chip or a tag narrows it; the chips above the grid name every active filter.",
        "«Все файлы» показывают весь индекс по месяцам. Заголовок месяца, год или тег сужают выбор; чипы над сеткой называют каждый включённый фильтр.",
    ),
    (
        "“Albums” is a tree of names and an order of files. “Calendar” walks the archive by year, month, week and day. “People” groups the faces the model found.",
        "«Альбомы» — дерево названий и порядок файлов. «Календарь» идёт по архиву годом, месяцем, неделей и днём. «Люди» собирают лица, найденные моделью.",
    ),
    (
        "“Duplicates & series” finds look-alike shots and marks the spare copy. “Integrity” compares two copies or a sha256 manifest. “Trash” keeps the files you set aside.",
        "«Дубликаты и серии» находят похожие снимки и помечают лишний. «Сверка» сравнивает две копии или манифест sha256. «Корзина» хранит отложенные файлы.",
    ),
    (
        "A click holds one file, Ctrl-click adds another, Shift-click takes a range, Ctrl+A takes everything found. The selection bar above the status line says what can be done with it.",
        "Щелчок выбирает один файл, Ctrl+щелчок добавляет ещё, Shift+щелчок берёт диапазон, Ctrl+A — всё найденное. Панель выбора над строкой состояния говорит, что с ним можно сделать.",
    ),

    // --- search and filters ------------------------------------------------------
    (
        "The field in the top bar searches by the content of the photos (“Semantic”) or by the text recognized on them (“By text”).",
        "Поле в верхней полосе ищет по содержимому снимков («Смысловой») или по распознанному на них тексту («По тексту»).",
    ),
    (
        "The “Search by path or date” field of the left panel is literal: “2024-05” finds May 2024, “vacation” finds a folder or a file with that word.",
        "Поле «Поиск по пути или дате» в левой панели понимает текст буквально: «2024-05» находит май 2024 года, «отпуск» — папку или файл с этим словом.",
    ),
    (
        "“No date” and “No preview” are filters too: they count the files that need attention and show exactly those. A tag chip keeps the files where that tag is above its threshold.",
        "«Без даты» и «Без превью» — тоже фильтры: они считают файлы, которым нужно внимание, и показывают именно их. Чип тега оставляет файлы, где этот тег выше порога.",
    ),

    // --- tags and the model ------------------------------------------------------
    (
        "CLIP tags are hints, not facts. A label is confident only when it leads the second label by the margin from “Settings → Tags”.",
        "Теги CLIP — подсказки, а не факты. Метка уверенна, только когда она опережает вторую на запас из «Настройки → Теги».",
    ),
    (
        "The dictionary of labels and prompts lives in “Settings → Tags”; “Recompute the tags” applies an edit from the stored vectors, without reading the photos again.",
        "Словарь меток и подсказок живёт в «Настройки → Теги»; «Пересчитать теги» применяет правку по сохранённым векторам, не читая снимки заново.",
    ),
    (
        "The model is downloaded only after consent in “Settings → AI model”. Weights are checked by sha256 and stored on disk; without the model the rest of the window works.",
        "Модель скачивается только после согласия в «Настройки → Модель ИИ». Веса проверяются по sha256 и лежат на диске; без модели остальное окно работает.",
    ),

    // --- people and faces --------------------------------------------------------
    (
        "“Find faces” builds the groups. A name saves the group and matches it to the free faces at the end of every pass.",
        "«Найти лица» собирают группы. Имя сохраняет группу и сопоставляет её со свободными лицами в конце каждого прохода.",
    ),
    (
        "An automatic match waits in “Quarantine” until you confirm it. “Not him” takes a face out of a group; a name pins a group and a split repairs a false merge.",
        "Автоматическое совпадение ждёт в «Карантине», пока вы его подтвердите. «Не он» убирает лицо из группы; имя закрепляет группу, а разделение исправляет ложное объединение.",
    ),
    (
        "The closeness threshold and the lead over the next person are under “Tuning”. A false merge is fixed by a split; no file and no face row is ever deleted by it.",
        "Порог близости и запас перед следующим человеком — под «Настройкой». Ложное объединение исправляется разделением; файлы и строки лиц при этом не удаляются.",
    ),

    // --- albums and export -------------------------------------------------------
    (
        "“+ New album” creates a node of the album tree; “Add to an album…” adds the picked files to it. The tree and the order are rows in the database.",
        "«+ Новый альбом» создаёт узел дерева; «В альбом…» кладёт в него отмеченные файлы. Дерево и порядок — строки в базе.",
    ),
    (
        "Renaming, moving and clearing an album change rows only. “Export to disk…” copies the files in album order after a plan is shown.",
        "Переименование, перенос и очистка альбома меняют только строки. «Выгрузить на диск…» копирует файлы в порядке альбома после показа плана.",
    ),

    // --- integrity ----------------------------------------------------------------
    (
        "“Compare the copies” reads two folders and answers what is missing, what differs and what is the same. “Write the manifest” writes a sha256 snapshot for a later check.",
        "«Сверить копии» читает две папки и отвечает, чего нет, что отличается и что совпадает. «Записать слепок» пишет снимок sha256 для будущей проверки.",
    ),
    (
        "The reminder to check counts from the settings and starts nothing by itself: “Check now” is a press. The report can be copied as text.",
        "Напоминание о сверке считается от настроек и само ничего не запускает: «Проверить сейчас» — это нажатие. Отчёт можно скопировать текстом.",
    ),

    // --- keyboard and pointer ----------------------------------------------------
    (
        "The mouse is enough for every action; the keys only make the frequent ones faster.",
        "Для любого действия достаточно мыши; клавиши лишь ускоряют частые.",
    ),
    (
        "Enter in the search field starts the search, Esc clears the selection or closes the full screen, Ctrl+A picks everything found.",
        "Enter в поле поиска запускает поиск, Esc снимает выбор или закрывает полный экран, Ctrl+A отмечает всё найденное.",
    ),
    (
        "In the full screen: ← and → change the file, Space plays or pauses a video, I opens the card, F11 switches the system full screen, Esc leaves.",
        "В полном экране: ← и → листают файлы, пробел включает и ставит видео на паузу, I открывает карточку, F11 включает системный полный экран, Esc выходит.",
    ),
    (
        "A right click on a tile or a row opens the file menu: copy the path, copy the name, show the file in the file manager.",
        "Правый щелчок по плитке или строке открывает меню файла: скопировать путь, скопировать имя, показать файл в файловом менеджере.",
    ),

    // --- privacy -----------------------------------------------------------------
    (
        "The app has two network uses and no others: downloading model weights after a press, and one check of the releases page at GitHub, asked once.",
        "У приложения ровно два сетевых действия: скачивание весов модели после нажатия и одна проверка страницы релизов на GitHub, о которой спрашивают один раз.",
    ),
    (
        "Nothing about the archive leaves the machine: no photo, path, name, date, tag, query or statistic is sent. Everything else works offline.",
        "Об архиве ничего не уходит с машины: ни снимок, ни путь, ни имя, ни дата, ни тег, ни запрос, ни статистика. Всё остальное работает без сети.",
    ),

    // --- the tour ------------------------------------------------------------------
    ("Welcome to photocat", "Добро пожаловать в photocat"),
    (
        "Everything for the family archive is in one window: the folder list on the left, the photos in the middle, the card on the right. The tour takes eleven short steps.",
        "Всё для семейного архива — в одном окне: список папок слева, снимки в середине, карточка справа. Тур — одиннадцать коротких шагов.",
    ),
    ("The working catalog", "Рабочий каталог"),
    (
        "The catalog block names the folder the views show. Its menu switches the scope, connects a new folder and starts the pass that reads only new and changed files.",
        "Блок рабочего каталога называет папку, которую показывают экраны. Его меню переключает охват, подключает новую папку и запускает проход, читающий только новые и изменившиеся файлы.",
    ),
    ("The seven views", "Семь экранов"),
    (
        "Library and tools, one click each. The number at the right explains the price before a click: groups, faces, files in the trash.",
        "Библиотека и инструменты — по одному щелчку. Число справа объясняет цену до нажатия: группы, лица, файлы в корзине.",
    ),
    ("Search by meaning", "Поиск по смыслу"),
    (
        "“Semantic” finds a cake, the sea or a document; “By text” finds a word recognized on a photo. The path/date field and the chips below the navigation stay literal filters.",
        "«Смысловой» находит торт, море или документ; «По тексту» — слово, распознанное на снимке. Поле пути и даты и чипы под навигацией остаются буквальными фильтрами.",
    ),
    ("Duplicates and series", "Дубликаты и серии"),
    (
        "The threshold decides what counts as the same shot. A group offers a “keep” and marks the spare copy; “Export the plan” writes a CSV into the cache — a report, not a deletion.",
        "Порог решает, что считается одним снимком. Группа предлагает «оставить» и помечает лишнее; «Экспорт плана» пишет CSV в кэш — отчёт, а не удаление.",
    ),
    (
        "Faces are detected and grouped by the model. A name pins a group; an automatic match waits in the quarantine until you confirm it.",
        "Модель находит лица и собирает их в группы. Имя закрепляет группу; автоматическое совпадение ждёт в карантине, пока вы его не подтвердите.",
    ),
    (
        "An album is a name and an order, never a copy. The same photos may lie in many albums; “Export to disk…” makes the copies the one explicit way.",
        "Альбом — это имя и порядок, не копия. Одни и те же снимки могут лежать в разных альбомах; «Выгрузить на диск…» — единственный явный способ сделать копии.",
    ),
    ("The calendar", "Календарь"),
    (
        "Year, month, week and day: the archive by time, with the size and the count of every period. A click walks deeper; the photos of the period stand below.",
        "Год, месяц, неделя и день: архив по времени, с объёмом и счётом каждого периода. Щелчок ведёт глубже; снимки периода стоят ниже.",
    ),
    (
        "Two copies or a manifest: the pass reads, compares and reports. It repairs nothing by itself and writes only its report.",
        "Две копии или манифест: проход читает, сравнивает и сообщает. Сам он ничего не исправляет и пишет только отчёт.",
    ),
    ("The trash", "Корзина"),
    (
        "The trash is a mark in the database: the file stays where it is. “Empty the trash” moves it to the OS trash only after a confirmation.",
        "Корзина — это отметка в базе: файл остаётся на месте. «Очистить корзину» переносит его в системную корзину только после подтверждения.",
    ),
    (
        "The language, the theme, the model, the tag dictionary, the preview profile and the external programs live here. Every change is saved at once.",
        "Здесь живут язык, тема, модель, словарь тегов, профиль превью и внешние программы. Каждое изменение сохраняется сразу.",
    ),

    // --- the tour's own controls ---------------------------------------------------
    ("Step {} of {}", "Шаг {} из {}"),
    ("Next", "Далее"),
    ("Back", "Назад"),
    ("Finish", "Готово"),
    ("Skip the tour", "Пропустить тур"),
];
