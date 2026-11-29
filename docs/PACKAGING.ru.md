# Упаковка и релизы

*English version: [PACKAGING.md](PACKAGING.md).*

Программа — один бинарник, а релиз — один GitHub-релиз с пакетом для каждой поддерживаемой системы.
Нет установщика, который пишет мимо пакетного менеджера, нет службы, нет автообновления и нет фонового
процесса: пакет кладёт на место `photocat`, его запись в меню и иконки, а базу, превью, лица и модели
программа держит в кэше пользователя.

## Что публикует релиз

Тег `vX.Y.Z` даёт на странице релиза такие файлы, а рядом — `SHA256SUMS.txt`:

| Файл | Система | Как ставится |
|---|---|---|
| `photocat_X.Y.Z_amd64.deb` | Ubuntu 24.04+, Debian 13+, Linux Mint 22+ (любая система с apt) | `sudo apt install ./photocat_X.Y.Z_amd64.deb` |
| `photocat-X.Y.Z-1-x86_64.pkg.tar.zst` | Arch Linux | `sudo pacman -U photocat-X.Y.Z-1-x86_64.pkg.tar.zst` |
| `photocat-X.Y.Z-linux-x86_64.tar.gz` | любой дистрибутив с glibc 2.39 или новее, которого нет выше | распаковать и запустить `./photocat` |
| `photocat-X.Y.Z-windows-x86_64.zip` | Windows 10/11, x86_64 | распаковать куда угодно, запустить `photocat.cmd` |
| `photocat-macos-X.Y.Z.dmg` | macOS 11+, Apple Silicon | открыть, перетащить `photocat.app` в «Программы» |
| `photocat-macos-X.Y.Z.tar.gz` | то же без образа диска, плюс обычный бинарник | распаковать и запустить |

`.deb` и пакет Arch ставят одно и то же дерево:

    /usr/bin/photocat
    /usr/share/applications/photocat.desktop
    /usr/share/icons/hicolor/{32x32,64x64,128x128,256x256}/apps/photocat.png
    /usr/share/doc/photocat/           (copyright, NOTICE, журнал изменений — в .deb)
    /usr/share/licenses/photocat/      (LICENSE, NOTICE — в пакете Arch)

## Что программе нужно от системы

- **glibc 2.39 или новее** в Linux — это Ubuntu 24.04, Debian 13, Linux Mint 22 и всё, что новее.
  Бинарник, собранный против нового glibc, на старой системе не запускается, поэтому границу задаёт
  образ сборки, и выбираем её не мы: готовый ONNX Runtime, который линкует `ort`, ссылается на
  `__isoc23_strtol` и `_M_replace_cold` — glibc 2.38 и libstdc++ от GCC 13, — а релиз, собранный в
  `ubuntu:22.04`, вообще не линкуется (замерено 2026-11-29). Поэтому Ubuntu 22.04 и Debian 12 пока не
  поддерживаются; см. последний раздел.
- **ALSA** (`libasound2`, на системах с 64-битным `time_t` — `libasound2t64`, в Arch — `alsa-lib`) для
  звука встроенного проигрывателя.
- **libjpeg-turbo внутри бинарника.** Крейту `turbojpeg` нужен 3.0 или новее (декодирование
  полноэкранного просмотрщика с DCT-масштабированием), а ни в одном Ubuntu LTS его нет: в 22.04 —
  2.1.2, в 24.04 — 2.1.5. Поэтому релиз линкует закреплённый 3.2.1 статически
  (`packaging/linux/install-deps.sh`), и `.deb` вообще не объявляет `libturbojpeg`. Пакет Arch,
  собранный `makepkg` из исходников, берёт системный `turbojpeg` — там он 3.x.
- **`ffmpeg`, `ffprobe` и `tesseract` необязательны** и никогда не кладутся в пакет (ADR 0023): без
  них работают фотографии, а обложки видео, запасной проигрыватель и распознавание текста названы
  недоступными. `photocat doctor` говорит, что есть.
- **Весов моделей в пакете нет** (218–393 МиБ, и они меняются с моделью, а не с кодом): программа
  скачивает их сама, по HTTPS, после явного нажатия в настройках (ADR 0047). Наружу ничего не уходит.

`.deb` рекомендует необязательные программы (`Recommends: ffmpeg, tesseract-ocr, tesseract-ocr-rus,
tesseract-ocr-eng`); `apt` ставит их по умолчанию, а `--no-install-recommends` оставляет без них.

## Как делается релиз

    git tag v0.1.0
    git push origin v0.1.0

Дальше `.github/workflows/release.yml` запускает пять заданий параллельно:

1. **Linux** — в контейнере `ubuntu:24.04`: `packaging/linux/install-deps.sh` ставит пакеты для
   сборки и собирает libjpeg-turbo 3.2.1 статически, затем релизная сборка, `strip`, дымовой тест
   `photocat --help`/`doctor`, затем `.deb` (`packaging/linux/make-deb.sh`) и `.tar.gz`. `.deb` перед
   публикацией ставится в контейнер и один раз запускается.
2. **Arch** — в контейнере `archlinux:base-devel`: `makepkg` по `packaging/arch/PKGBUILD` от
   непривилегированного сборщика, затем пакет ставится через `pacman -U`, запускается один раз и
   снимается.
3. **Windows** — на `windows-2022` с тулчейном MSVC: релизная сборка, затем переносимая папка —
   `photocat.exe`, `DirectML.dll` и остальные DLL, которые загрузка `ort` оставляет в
   `target\release`, четыре DLL среды VC++, две запускалки и два readme (ADR 0050).
4. **macOS** — на `macos-14`: `aarch64-apple-darwin`, затем `packaging/macos/make-app.sh` собирает
   `photocat.app` (Info.plist, `.icns` из `assets/photocat-1024.png`, подпись ad-hoc), `.dmg` и
   `.tar.gz` с бандлом и обычным бинарником.
5. **Публикация** — скачивает все артефакты, пишет `SHA256SUMS.txt`, создаёт GitHub-релиз и
   прикладывает к нему всё. Тег с `-alpha`, `-beta` или `-rc` публикуется как предварительный релиз.

`workflow_dispatch` собирает те же артефакты, ничего не публикуя (задание Arch пропускается: оно
собирает из тега, а у ручного запуска его нет). Так и проверяется сам конвейер перед настоящим
релизом.

Когда релиз опубликован, шестое задание отправляет анонс в канал Telegram — тот же тег, версию и
ссылку на релиз, и ничего больше (см. ниже).

Версия берётся из `Cargo.toml`, и тег, который с ней не совпадает, останавливает задание Linux до
начала сборки.

## Arch User Repository

Запись в AUR называется `photocat`: пакет собирается из релизного архива тега и проверяет его
`sha256` — ровно та форма, которую AUR и ждёт. Настройка делается один раз:

1. аккаунт на [aur.archlinux.org](https://aur.archlinux.org) — никакого одобрения не нужно;
2. открытый SSH-ключ, зарегистрированный там: *My Account → SSH Public Key*.

Дальше релиз — одна команда из репозитория:

    packaging/arch/push-to-aur.sh 0.1.0            # пишет PKGBUILD + .SRCINFO, коммитит, отправляет
    packaging/arch/push-to-aur.sh 0.1.0 --dry-run  # то же без отправки

Она запускает `release-pkgbuild.sh` (архив тега, его `sha256`, `.SRCINFO`), клонирует
`ssh://aur@aur.archlinux.org/photocat.git`, коммитит и отправляет. Нужен `makepkg` (Arch или
контейнер `archlinux:base-devel`); сам пакет здесь не собирается — его соберёт AUR для того, кто
будет ставить.

PKGBUILD в репозитории — тот же файл, что лежит в AUR, и держится на последнем релизе: `pkgver` и
контрольную сумму пишет `release-pkgbuild.sh`, а `pkgrel` поднимается руками, когда изменилась
только упаковка.

AUR кормится этой командой, а не CI, намеренно: ей нужен SSH-ключ владельца, а ключ, лежащий в
секрете CI, может опубликовать всё, до чего дотянется. Релизный workflow при этом собирает и
публикует пакет Arch сам, из того же PKGBUILD.

## Пост в канал

После релиза workflow `Release` отправляет одно сообщение в Telegram:

- текст — `packaging/telegram/message.ru.md` (английский источник того же текста —
  `message.md`); workflow подставляет в него `@VERSION@` и `@URL@`;
- сообщение отправляется простым текстом — без режима разбора Markdown, чтобы никакое экранирование
  его не сломало;
- `TELEGRAM_BOT_TOKEN` и `TELEGRAM_CHAT_ID` живут в секретах репозитория (*Settings → Secrets and
  variables → Actions*). Без них шаг печатает одну строку и ничего не отправляет, так что форк
  репозитория выпускает релизы как обычно;
- бот создаётся через [@BotFather](https://t.me/BotFather) (`/newbot`), добавляется в канал
  администратором, а chat id — это `@имя_канала` или число `-100…`.

В посте есть версия и ссылка на релиз, и больше ничего: ни путей, ни счётчиков, ни статистики
архива (`AGENTS.md` §1 — про архив владельца наружу не уходит ничего). Если секреты появились уже
после релиза, пост отправляется повторным запуском одного задания: *Actions → Release → запуск
тега → Re-run failed jobs* (задание `announce` читает только тег и файл workflow, ничего не
пересобирает).

## Собрать пакет руками

Каждый рецепт лежит в репозитории и не зависит от GitHub.

**Linux (тот же образ и те же шаги, что в CI):**

    bash packaging/linux/build-in-docker.sh      # dist/*.deb и dist/*.tar.gz; нужен docker

**Arch Linux:**

    cd packaging/arch && makepkg -si             # собирает из текущего тега и ставит

**Windows:** `cargo build --release`, затем скопировать в одну папку `photocat.exe`, DLL из
`target\release`, `msvcp140.dll`, `msvcp140_1.dll`, `vcruntime140.dll`, `vcruntime140_1.dll` (из
`C:\Windows\System32`), `packaging/windows/*.cmd` и readme.

**macOS (Apple Silicon):**

    cargo build --release --target aarch64-apple-darwin
    bash packaging/macos/make-app.sh target/aarch64-apple-darwin/release/photocat 0.1.0 dist

Первая сборка на машине скачивает двоичные файлы ONNX Runtime, которые поставляет `ort` для этой цели
(`~/.cache/ort.pyke.io`, ~100 МиБ; CI их тоже кэширует). В `Cargo.toml` `ort` взят с `tls-rustls`,
поэтому заголовки OpenSSL не нужны нигде; сама программа по той же причине использует `rustls`
(ADR 0047).

## Известные ограничения

- **Загрузка для Windows не подписана**, поэтому при первом запуске SmartScreen показывает «Система
  Windows защитила ваш компьютер»: «Подробнее» → «Выполнить всё равно». **Бандл macOS не нотаризован**,
  поэтому Gatekeeper не пускает первый запуск: правый клик → «Открыть» или
  `xattr -dr com.apple.quarantine /Applications/photocat.app`. И то, и другое требует платного
  сертификата и шага нотаризации, которого пока нет.
- **macOS — только Apple Silicon.** У готового ONNX Runtime, который линкует `ort`, нет сборки
  `x86_64-apple-darwin`, поэтому Intel-маку понадобился бы ONNX Runtime из исходников или режим
  `load-dynamic` с `libonnxruntime.dylib`, поставленным руками. Нет ни того, ни другого: сборки под
  Intel не существует — вместо того чтобы существовать и падать на ML-проходах.
- **Alpine и другие musl-системы не поддерживаются**: релиз слинкован с glibc.
- **Ubuntu 22.04 и Debian 12 пока не работают.** Их glibc (2.35 и 2.36) старше, чем нужно готовому
  ONNX Runtime, который линкует `ort` (2.38), и в них libjpeg-turbo 2.x. Выход замерен, а не выдуман:
  собственный `libonnxruntime.so` 1.31.1 от Microsoft просит не новее `GLIBC_2.28`, поэтому режим
  `load-dynamic` у `ort` с этой библиотекой в пакете работал бы там — рецепт и его цена (второй
  пакет и конец «одного бинарника» на Linux) лежат в `plan/BACKLOG.md` § M28.2.
- **Нет AppImage, Flatpak и Snap.** `.deb` и пакет Arch ставят в дерево самой системы, а `.tar.gz` —
  запасной путь для остальных (ADR 0053).
- **Записи в AUR пока нет.** `packaging/arch/PKGBUILD` — то, что можно было бы туда отправить; он
  берёт исходники через `git+https://…#tag=v$pkgver`, поэтому отправленная копия перешла бы на
  релизный архив и `updpkgsums`.
- **Релиз не герметичен**: `ort` скачивает свою сборку ONNX Runtime с CDN pyke во время компиляции,
  так что сборке нужна сеть. Это цена статической линковки 58 МБ рантайма.
