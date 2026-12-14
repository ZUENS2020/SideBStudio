@echo off
setlocal
if not defined VCToolsInstallDir call "D:\VS2022\VC\Auxiliary\Build\vcvars64.bat" >nul
if errorlevel 1 exit /b 1
cl /nologo /std:c++17 /O2 /EHsc /MT /Fo:out\worker.obj /Fe:target\release\side-b-worker.exe sandbox\worker.cpp
