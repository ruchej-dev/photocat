photocat — a local-first catalog for a family photo archive
==========================================================

Everything is in this folder. Start the program with `photocat.cmd`; the archive itself is never
changed: no file is renamed, moved or deleted.

Where the data lives
--------------------
The launcher keeps the database, the previews, the face crops and the models in `data\`, next to
`photocat.exe`. The whole folder is the application: copy it to another disk or another computer and
everything comes along. Without the launcher the program uses `%LOCALAPPDATA%\photocat`.

The ML weights (the tags, the search, the faces) are not in this folder: they are ~200 MiB and are
downloaded by the program itself, from Settings, after you press “Download model” — nothing is sent
anywhere and nothing is downloaded without that press.

Optional programs
-----------------
`ffmpeg` and `ffprobe` give a video its cover frame, its duration and its resolution, and `tesseract`
reads text from documents and screenshots. Without them everything else works and the program says
which part is unavailable. The program never installs anything by itself.

If the window does not open
---------------------------
Try `photocat-gl.cmd`: it draws through OpenGL instead of D3D12. The folder carries the Microsoft
VC++ runtime DLLs and `DirectML.dll` because the program needs them; keep them next to the exe.

Windows may show “Windows protected your PC” for a program downloaded from the internet: that is the
SmartScreen warning of an unsigned program. *More info → Run anyway* starts it.

Command line
------------
`photocat.exe index FOLDER`, `stats`, `dupes`, `faces`, `ocr`, `embed`, `search`, `doctor`,
`settings`, `gui` — `photocat.exe --help` lists them, and `docs/` of the repository explains them.

License: Apache 2.0 (see LICENSE.txt). The project: https://github.com/ruchej-dev/photocat
