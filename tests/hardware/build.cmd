@echo off
setlocal
call "%~1\VC\Auxiliary\Build\vcvars32.bat" >nul || exit /b 1
cl /nologo /W4 /O2 /MT /Fe:Decimal.exe "%~dp0Decimal.cpp" || exit /b 1
Decimal.exe
if errorlevel 1 (
    echo Could not generate decimal references. Check CPU support for POPCNT, BMI1 and LZCNT.
    exit /b 1
)
"%VCToolsInstallDir%bin\Hostx64\x64\ml64.exe" /nologo /c /FoReference.obj "%~dp0Reference.asm" || exit /b 1
"%VCToolsInstallDir%bin\Hostx64\x64\link.exe" /nologo /machine:x64 /dll /noentry /export:Observe /out:Reference.dll Reference.obj || exit /b 1
endlocal
