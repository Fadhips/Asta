$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location "$PSScriptRoot/.."
$rc = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\rc.exe" |
    Sort-Object FullName -Descending | Select-Object -First 1
New-Item -ItemType Directory -Force dist | Out-Null
& $rc.FullName /nologo /fo dist\asta.res packaging\asta.rc
cargo rustc --target-dir target --release --locked -- -C "link-arg=$PWD\dist\asta.res"
$version = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
Get-Item target/release/asta.exe
# webview2-com links the loader statically on MSVC.
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" /V2 /DMSVC "/DNATIVE_EXE=$PWD\target\release\asta.exe" "/DVERSION=$version" packaging\windows.nsi
