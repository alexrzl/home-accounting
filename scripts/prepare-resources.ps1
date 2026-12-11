#Requires -Version 5.1
<#
.SYNOPSIS
  Sprint 8: собрать release CLI и заполнить gui/src-tauri/resources/ для NSIS-инсталлятора.

.DESCRIPTION
  Собирает gui/src-tauri/resources/:
    ocr/        — пакет finance_ocr из repo ocr/finance_ocr (без __pycache__/tests/.pyc)
    python/     — portable Python 3.13 из C:\Python313 (python.exe/pythonw/python313.dll/
                  python3.dll/vcruntime/DLLs/Lib) + только OCR-пакеты из user site-packages
                  (cv2/numpy/numpy.libs/PIL/pyzbar/pytesseract/qrcode) и их зависимости;
                  PyQt6/openai/litellm/mypy/pytest и пр. не копируются.
    tesseract/  — tesseract.exe + все DLL + tessdata/{eng,rus,osd}.traineddata
    bin/        — release CLI finance.exe (cargo build --release -p finance-cli)

  Затем проверяет, что portable Python импортирует cv2/numpy/pytesseract/pyzbar/PIL/qrcode,
  и печатает размеры каталогов.

.NOTES
  Каталог resources/ в .gitignore (крупные бинарники — не коммитить).
#>
[CmdletBinding()]
param(
    [string]$PythonHome = 'C:\Python313',
    [string]$UserSite = (Join-Path $env:APPDATA 'Python\Python313\site-packages'),
    [string]$TesseractRoot = (Join-Path $env:LOCALAPPDATA 'Tesseract-OCR')
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0

$RepoRoot     = Split-Path -Parent $PSScriptRoot
$ResourcesDir = Join-Path $RepoRoot 'gui\src-tauri\resources'

function Write-Step([string]$Message) {
    Write-Host ("[prepare-resources] {0}" -f $Message)
}

function Invoke-Robocopy {
    param(
        [Parameter(Mandatory = $true)][string]$Source,
        [Parameter(Mandatory = $true)][string]$Destination,
        [string[]]$ExcludeDirs = @(),
        [string[]]$ExcludeFiles = @(),
        [Parameter(Mandatory = $true)][string]$LogLabel
    )
    if (-not (Test-Path -LiteralPath $Source)) { throw "source missing: $Source" }
    New-Item -ItemType Directory -Force -Path $Destination | Out-Null
    $xd = @()
    if ($ExcludeDirs.Count -gt 0) { $xd = @('/XD') + $ExcludeDirs }
    $xf = @()
    if ($ExcludeFiles.Count -gt 0) { $xf = @('/XF') + $ExcludeFiles }
    robocopy $Source $Destination /E /NFL /NDL /NJH /NJS /NP /R:2 /W:2 /MT:16 @xd @xf | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "robocopy failed (exit $LASTEXITCODE): $LogLabel" }
}

function Format-SizeMB([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return ("{0} = MISSING" -f $Path) }
    $bytes = (Get-ChildItem -LiteralPath $Path -Recurse -File -ErrorAction SilentlyContinue |
        Measure-Object -Property Length -Sum).Sum
    return ("{0} = {1:N1} MB" -f $Path, ($bytes / 1MB))
}

function Main {
    Write-Step "resources dir: $ResourcesDir"

    # 1. Очистить генерируемые подкаталоги (идемпотентность).
    foreach ($sub in 'python', 'tesseract', 'bin', 'ocr') {
        $p = Join-Path $ResourcesDir $sub
        if (Test-Path -LiteralPath $p) { Remove-Item -LiteralPath $p -Recurse -Force }
    }

    # 2. OCR-пакет finance_ocr.
    Write-Step 'copy ocr/finance_ocr'
    $ocrSrc = Join-Path $RepoRoot 'ocr\finance_ocr'
    $ocrDst = Join-Path $ResourcesDir 'ocr\finance_ocr'
    Invoke-Robocopy -Source $ocrSrc -Destination $ocrDst `
        -ExcludeDirs @('__pycache__', 'tests') `
        -ExcludeFiles @('*.pyc', '*.pyo') -LogLabel 'ocr/finance_ocr'

    # 3. Portable Python 3.13.
    Write-Step 'assemble python/'
    if (-not (Test-Path -LiteralPath $PythonHome)) { throw "Python not found: $PythonHome" }
    $pyDir = Join-Path $ResourcesDir 'python'
    New-Item -ItemType Directory -Force -Path $pyDir | Out-Null
    foreach ($f in 'python.exe', 'pythonw.exe', 'python313.dll', 'python3.dll',
        'vcruntime140.dll', 'vcruntime140_1.dll') {
        $s = Join-Path $PythonHome $f
        if (Test-Path -LiteralPath $s) { Copy-Item -LiteralPath $s -Destination $pyDir -Force }
    }
    Invoke-Robocopy -Source (Join-Path $PythonHome 'DLLs') -Destination (Join-Path $pyDir 'DLLs') `
        -ExcludeDirs @('__pycache__') -ExcludeFiles @('*.pyc', '*.pyo') -LogLabel 'python/DLLs'
    Invoke-Robocopy -Source (Join-Path $PythonHome 'Lib') -Destination (Join-Path $pyDir 'Lib') `
        -ExcludeDirs @('test', 'tests', 'idlelib', 'turtledemo', 'tkinter', 'ensurepip', 'site-packages', '__pycache__') `
        -ExcludeFiles @('*.pyc', '*.pyo') -LogLabel 'python/Lib'
    # site-packages не копируем целиком: там PyQt6/openai/litellm/mypy и т.п.
    # Для OCR нужен только узкий набор пакетов (и их зависимости).
    $siteDst = Join-Path $pyDir 'Lib\site-packages'
    New-Item -ItemType Directory -Force -Path $siteDst | Out-Null
    $ocrPackages = @('cv2', 'numpy', 'numpy.libs', 'PIL', 'pytesseract', 'pyzbar', 'qrcode', 'packaging')
    foreach ($package in $ocrPackages) {
        $source = Join-Path $UserSite $package
        if (Test-Path -LiteralPath $source) {
            Copy-Item -LiteralPath $source -Destination $siteDst -Recurse -Force
        }
        elseif ($package -eq 'packaging') {
            $fallback = Join-Path (Join-Path $PythonHome 'Lib\site-packages') $package
            if (Test-Path -LiteralPath $fallback) {
                Copy-Item -LiteralPath $fallback -Destination $siteDst -Recurse -Force
            }
        }
        else {
            Write-Warning "missing OCR package: $source"
        }
    }
    $runtimeSite = Join-Path $PythonHome 'Lib\site-packages'
    $typingExtensions = Join-Path $UserSite 'typing_extensions.py'
    if (-not (Test-Path -LiteralPath $typingExtensions)) {
        $typingExtensions = Join-Path $runtimeSite 'typing_extensions.py'
    }
    if (Test-Path -LiteralPath $typingExtensions) {
        Copy-Item -LiteralPath $typingExtensions -Destination $siteDst -Force
    }

    # 4. Проверка portable Python.
    # DLL загрузчика должны лежать рядом с exe (GUI/CLI), иначе Windows не
    # найдёт python313.dll до выполнения configure_bundled_runtime.
    foreach ($dll in 'python313.dll', 'python3.dll', 'vcruntime140.dll', 'vcruntime140_1.dll') {
        $source = Join-Path $pyDir $dll
        if (Test-Path -LiteralPath $source) {
            Copy-Item -LiteralPath $source -Destination $ResourcesDir -Force
        }
    }
    Write-Step 'verify portable python imports'
    $pyExe = Join-Path $pyDir 'python.exe'
    $sitePkgs = Join-Path $pyDir 'Lib\site-packages'
    $oldHome = $env:PYTHONHOME; $oldPath = $env:PYTHONPATH
    $env:PYTHONHOME = $pyDir
    $env:PYTHONPATH = $sitePkgs
    try {
        & $pyExe -c "import cv2, numpy, pytesseract, pyzbar, PIL, qrcode; import sys; print('python', sys.version.split()[0]); print('cv2', cv2.__version__, 'numpy', numpy.__version__, 'PIL', PIL.__version__)"
        if ($LASTEXITCODE -ne 0) { throw "portable python import check failed (exit $LASTEXITCODE)" }
    }
    finally {
        $env:PYTHONHOME = $oldHome
        $env:PYTHONPATH = $oldPath
    }

    # 5. Tesseract.
    Write-Step 'assemble tesseract/'
    if (-not (Test-Path -LiteralPath $TesseractRoot)) { throw "Tesseract not found: $TesseractRoot" }
    $tsDir = Join-Path $ResourcesDir 'tesseract'
    New-Item -ItemType Directory -Force -Path $tsDir | Out-Null
    Copy-Item -LiteralPath (Join-Path $TesseractRoot 'tesseract.exe') -Destination $tsDir -Force
    Get-ChildItem -LiteralPath $TesseractRoot -Filter '*.dll' -File |
        ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $tsDir -Force }
    $tsDataDst = Join-Path $tsDir 'tessdata'
    New-Item -ItemType Directory -Force -Path $tsDataDst | Out-Null
    foreach ($lang in 'eng', 'rus', 'osd') {
        Copy-Item -LiteralPath (Join-Path $TesseractRoot "tessdata\$lang.traineddata") -Destination $tsDataDst -Force
    }
    foreach ($cfg in 'configs', 'tessconfigs') {
        $s = Join-Path $TesseractRoot "tessdata\$cfg"
        if (Test-Path -LiteralPath $s) { Copy-Item -LiteralPath $s -Destination $tsDataDst -Recurse -Force }
    }
    & (Join-Path $tsDir 'tesseract.exe') --version 2>&1 | Select-Object -First 1 | ForEach-Object { Write-Host "[tesseract] $_" }

    # 6. Release CLI.
    Write-Step 'cargo build --release -p finance-cli'
    Push-Location $RepoRoot
    try {
        cargo build --release -p finance-cli
        if ($LASTEXITCODE -ne 0) { throw "cargo build finance-cli failed (exit $LASTEXITCODE)" }
    }
    finally { Pop-Location }

    $cliExe = Join-Path $RepoRoot 'target\release\finance.exe'
    if (-not (Test-Path -LiteralPath $cliExe)) { throw "CLI binary missing: $cliExe" }
    $binDir = Join-Path $ResourcesDir 'bin'
    New-Item -ItemType Directory -Force -Path $binDir | Out-Null
    Copy-Item -LiteralPath $cliExe -Destination (Join-Path $binDir 'finance.exe') -Force
    # CLI в bin/ грузит python313.dll до configure_bundled_runtime — DLL
    # должны лежать рядом с exe (как и в корне установки для GUI).
    foreach ($dll in 'python313.dll', 'python3.dll', 'vcruntime140.dll', 'vcruntime140_1.dll') {
        $source = Join-Path $pyDir $dll
        if (Test-Path -LiteralPath $source) {
            Copy-Item -LiteralPath $source -Destination $binDir -Force
        }
    }

    # 7. Итоговые размеры.
    Write-Step 'sizes:'
    foreach ($sub in 'python', 'tesseract', 'bin', 'ocr') {
        Write-Host ("  " + (Format-SizeMB (Join-Path $ResourcesDir $sub)))
    }
    Write-Host ("  " + (Format-SizeMB $ResourcesDir))
    Write-Step 'done'
}

Main
