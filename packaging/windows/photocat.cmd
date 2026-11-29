@echo off
rem Portable launcher: the database, the previews, the faces and the models stay in `data\` next to
rem the program, so the folder is the whole application and nothing is written to the user profile.
setlocal
set "PHOTOCAT_CACHE=%~dp0data"
start "" "%~dp0photocat.exe" gui
