@echo off
rem The same as `photocat.cmd`, but the window is drawn through OpenGL instead of D3D12: the
rem fallback for an older graphics driver or a virtual machine where the default backend refuses.
setlocal
set "PHOTOCAT_CACHE=%~dp0data"
set "WGPU_BACKEND=gl"
start "" "%~dp0photocat.exe" gui
