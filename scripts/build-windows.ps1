#Requires -Version 5.1
<#
.SYNOPSIS
  Sprint 8: собрать NSIS-инсталлятор Windows (resources + `npx tauri build --bundles nsis`).

.DESCRIPTION
  1. Вызывает prepare-resources.ps1 (CLI + resources/).
  2. `npx tauri build --bundles nsis`.
  3. Находит gui/src-tauri/target/release/bundle/nsis/*.exe, печатает путь/размер.
  4. Если доступен 7-Zip — проверяет наличие ключевых ресурсов внутри установщика.

.NOTES
  webviewInstallMode = offlineInstaller: Tauri на этапе сборки скачивает (~127 МБ) и
  вшивает offline-инсталлятор WebView2, поэтому конечный установщик ставит WebView2
  офлайн. Сама сборка при первом прогоне требует сеть (кэшируется в таuri cache).
#>
[CmdletBinding()]
param(
    [switch]$SkipPrepare,
    [string]$PythonHome,
    [string]$UserSite,
    [string]$TesseractRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0

$RepoRoot = Split-Path -Parent $PSScriptRoot
$scriptParameters = $PSBoundParameters

function Write-Step([string]$Message) {
    Write-Host ("[build-windows] {0}" -f $Message)
}

function Main {
    if (-not $SkipPrepare) {
        Write-Step 'prepare-resources.ps1'
        $prepareArgs = @{}
        foreach ($name in 'PythonHome', 'UserSite', 'TesseractRoot') {
            if ($scriptParameters.ContainsKey($name)) { $prepareArgs[$name] = Get-Variable -Name $name -ValueOnly }
        }
        & (Join-Path $PSScriptRoot 'prepare-resources.ps1') @prepareArgs
        if ($LASTEXITCODE -ne 0) { throw "prepare-resources.ps1 failed (exit $LASTEXITCODE)" }
    }

    Write-Step 'npx tauri build --bundles nsis'
    Push-Location (Join-Path $RepoRoot 'gui')
    try {
        npx tauri build --bundles nsis
        if ($LASTEXITCODE -ne 0) { throw "tauri build failed (exit $LASTEXITCODE)" }
    }
    finally { Pop-Location }

    # Workspace Cargo.toml объединяет target/ в корне репозитория, поэтому Tauri
    # кладёт bundle в <repo>/target/release/bundle/nsis, а не в gui/src-tauri/target.
    $candidates = @(
        (Join-Path $RepoRoot 'target\release\bundle\nsis'),
        (Join-Path $RepoRoot 'gui\src-tauri\target\release\bundle\nsis')
    )
    $installer = $null
    foreach ($nsisDir in $candidates) {
        if (-not (Test-Path -LiteralPath $nsisDir)) { continue }
        $installer = Get-ChildItem -LiteralPath $nsisDir -Filter '*.exe' -File |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($installer) { break }
    }
    if (-not $installer) { throw "installer not found in: $($candidates -join '; ')" }

    Write-Host ("INSTALLER: " + $installer.FullName)
    Write-Host ("SIZE_MB: {0:N1}" -f ($installer.Length / 1MB))

    # Проверка ресурсов внутри установщика (NSIS читается 7-Zip).
    $sevenZip = @("$env:ProgramFiles\7-Zip\7z.exe", "${env:ProgramFiles(x86)}\7-Zip\7z.exe") |
        Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if ($sevenZip) {
        Write-Step 'verify resources inside installer (7z)'
        $list = (& $sevenZip l $installer.FullName 2>&1 | Out-String)
        foreach ($needle in 'python\python.exe', 'python\python313.dll',
            'tesseract\tesseract.exe', 'tesseract\tessdata\rus.traineddata',
            'ocr\finance_ocr\__init__.py', 'bin\finance.exe') {
            $hit = $list -match [regex]::Escape($needle)
            Write-Host ("  INSTALLER_HAS {0}: {1}" -f $needle, [bool]$hit)
        }
    }
    else {
        Write-Warning '7-Zip not found; skipping installer content verification'
    }
}

Main
