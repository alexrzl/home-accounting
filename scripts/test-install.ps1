#Requires -Version 5.1
<#
.SYNOPSIS
  Sprint 8: тихая установка NSIS в %TEMP%\finance-install-test + проверка файлов + очистка.

.DESCRIPTION
  installer.exe /S /D=<temp> (через Start-Process -Wait, т.к. NSIS — GUI-приложение и
  `&` не ждёт его завершения). Проверяет GUI-exe и bundled-ресурсы, запускает
  resources/bin/finance.exe --version, затем удаляет тестовую установку
  (uninstall.exe /S, иначе Remove-Item).

.NOTES
  Ресурсы Tauri 2 (map "resources/": "") кладутся в КОРЕНЬ $INSTDIR (не в resources/):
    $INSTDIR\finance-gui.exe, $INSTDIR\python\..., $INSTDIR\tesseract\...,
    $INSTDIR\ocr\..., $INSTDIR\bin\finance.exe.
  Имя GUI-исполняемого файла — finance-gui.exe (имя cargo-пакета), а не Finance.exe.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$InstallerPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0

$InstallDir = Join-Path $env:TEMP 'finance-install-test'

function Write-Step([string]$Message) {
    Write-Host ("[test-install] {0}" -f $Message)
}

function Main {
    if (-not (Test-Path -LiteralPath $InstallerPath)) { throw "installer missing: $InstallerPath" }

    Write-Step "clean + install to $InstallDir"
    if (Test-Path -LiteralPath $InstallDir) { Remove-Item -LiteralPath $InstallDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

    # NSIS /D= должен быть последним аргументом; путь без пробелов (Temp).
    $proc = Start-Process -FilePath $InstallerPath -ArgumentList "/S /D=$InstallDir" -Wait -PassThru
    Write-Host ("installer exit code: {0}" -f $proc.ExitCode)

    Write-Step 'verify installed files'
    $required = @(
        'finance-gui.exe',                 # GUI (имя cargo-пакета)
        'python\python.exe',
        'python\python313.dll',
        'tesseract\tesseract.exe',
        'tesseract\tessdata\rus.traineddata',
        'ocr\finance_ocr\__init__.py',
        'bin\finance.exe'                  # CLI
    )
    $allOk = $true
    foreach ($rel in $required) {
        $f = Join-Path $InstallDir $rel
        $ok = Test-Path -LiteralPath $f
        if (-not $ok) { $allOk = $false }
        Write-Host ("  {0}: {1}" -f $rel, $ok)
    }

    Write-Step 'run bin/finance.exe --version'
    $cli = Join-Path $InstallDir 'bin\finance.exe'
    if (Test-Path -LiteralPath $cli) {
        & $cli --version
        Write-Host ("cli --version exit code: {0}" -f $LASTEXITCODE)
    }
    else { Write-Warning 'CLI not installed; skipping --version' }

    Write-Step 'cleanup'
    $uninst = Join-Path $InstallDir 'uninstall.exe'
    if (Test-Path -LiteralPath $uninst) {
        Start-Process -FilePath $uninst -ArgumentList '/S' -Wait | Out-Null
        Start-Sleep -Milliseconds 500
    }
    if (Test-Path -LiteralPath $InstallDir) { Remove-Item -LiteralPath $InstallDir -Recurse -Force }
    Write-Host ("install dir removed: {0}" -f (-not (Test-Path -LiteralPath $InstallDir)))
    Write-Host ("ALL_FILES_PRESENT: {0}" -f $allOk)
    if (-not $allOk) { throw "some expected files are missing" }
}

Main
