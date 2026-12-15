param([Parameter(ValueFromRemainingArguments = $true)][string[]]$AppArgs)

$ErrorActionPreference = 'Stop'
$native = Split-Path $PSScriptRoot -Parent
$app = Split-Path $native -Parent
$exe = Join-Path (Split-Path $app -Parent) '.artifacts\cargo-native\native-watch\aquilum-native.exe'

if (-not $AppArgs) {
    $AppArgs = @()
}
$AppArgs += '--keep-position'

$cargoArgs = @(
    'build', '-p', 'aquilum-native', '--profile', 'native-watch',
    '--config', "profile.native-watch.inherits='dev'",
    '--config', "profile.native-watch.package.'*'.opt-level=3",
    '--config', 'profile.native-watch.opt-level=3',
    '--config', 'profile.native-watch.debug-assertions=false',
    '--config', "profile.native-watch.debug='line-tables-only'",
    '--config', 'profile.native-watch.incremental=false'
)

$watched = @(
    (Join-Path $native 'src'),
    (Join-Path $native 'build.rs'),
    (Join-Path $native 'Cargo.toml'),
    (Join-Path $app 'core\src'),
    (Join-Path $native 'assets')
)

function Get-Stamp {
    $latest = [datetime]::MinValue
    foreach ($path in $watched) {
        if (-not (Test-Path $path)) { continue }
        foreach ($file in Get-ChildItem $path -Recurse -File -ErrorAction SilentlyContinue) {
            if ($file.LastWriteTimeUtc -gt $latest) { $latest = $file.LastWriteTimeUtc }
        }
    }
    $latest
}

function Quote([string]$arg) {
    if ($arg -match '[\s"]') { '"' + ($arg -replace '"', '\"') + '"' } else { $arg }
}

function Stop-App($process) {
    if (-not $process -or $process.HasExited) { return }
    [void]$process.CloseMainWindow()
    if (-not $process.WaitForExit(5000)) { $process.Kill() }
}

function Build {
    Write-Host ''
    Write-Host ("[{0:HH:mm:ss}] сборка..." -f (Get-Date)) -ForegroundColor Cyan
    $old = "$exe.old"
    Remove-Item $old -Force -ErrorAction SilentlyContinue
    if (Test-Path $exe) { Move-Item $exe $old -Force }
    Push-Location $app
    try { & cargo @cargoArgs } finally { Pop-Location }
    $built = $LASTEXITCODE -eq 0
    if (-not (Test-Path $exe) -and (Test-Path $old)) { Move-Item $old $exe }
    $built
}

Get-Process aquilum-app, aquilum-native -ErrorAction SilentlyContinue | ForEach-Object { Stop-App $_ }
$process = $null
$stamp = Get-Stamp
try {
    while ($true) {
        if (Build) {
            Stop-App $process
            $process = Start-Process $exe -ArgumentList (($AppArgs | ForEach-Object { Quote $_ }) -join ' ') -PassThru
            Write-Host ("[{0:HH:mm:ss}] окно запущено, жду правок (Ctrl+C — выход)" -f (Get-Date)) -ForegroundColor Green
        } else {
            Write-Host 'Сборка не удалась — прежнее окно работает, жду исправления.' -ForegroundColor Yellow
        }
        do {
            Start-Sleep -Milliseconds 500
            $next = Get-Stamp
        } while ($next -eq $stamp)
        do {
            $stamp = $next
            Start-Sleep -Milliseconds 500
            $next = Get-Stamp
        } while ($next -ne $stamp)
    }
} finally {
    Stop-App $process
}
