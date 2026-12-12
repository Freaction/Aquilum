param(
    [int]$Api = 36,
    [string]$Tag = '',
    [string]$Size = '1080x2400',
    [int]$Density = 420,
    [int]$Memory = 4096,
    [switch]$Install
)

$ErrorActionPreference = 'Continue'
. "$PSScriptRoot\env.ps1"

$root = if ($env:AQUILUM_EMULATOR_ROOT) { $env:AQUILUM_EMULATOR_ROOT } else { $AndroidRoot }
$sdk = "$root\Sdk"
if (-not (Test-Path "$sdk\licenses")) { Copy-Item -Recurse "$env:ANDROID_HOME\licenses" "$sdk\licenses" }
if (-not (Test-Path "$sdk\platform-tools")) { New-Item -ItemType Junction -Path "$sdk\platform-tools" -Target "$env:ANDROID_HOME\platform-tools" | Out-Null }
$tags = if ($Tag) { @($Tag) } else { @('google_apis_playstore', 'google_apis', 'default') }
$Tag = $tags | Where-Object { Test-Path "$sdk\system-images\android-$Api\$_\x86_64\system.img" } | Select-Object -First 1
foreach ($candidate in $tags) {
    if ($Tag) { break }
    cmd /c "`"$env:ANDROID_HOME\cmdline-tools\latest\bin\sdkmanager.bat`" --sdk_root=`"$sdk`" --install emulator `"system-images;android-$Api;$candidate;x86_64`" 2>&1" | Select-String -NotMatch 'Unzipping|\[#|\[\.'
    if (Test-Path "$sdk\system-images\android-$Api\$candidate\x86_64\system.img") { $Tag = $candidate }
}
if (-not $Tag) { throw "no x86_64 image for API $Api" }

$name = "android-$Api-$Tag"
$avd = "$root\avd\$name.avd"
New-Item -ItemType Directory -Force $avd | Out-Null
$width, $height = $Size -split 'x'
$playStore = if ($Tag -like '*playstore*') { 'true' } else { 'false' }
@(
    "AvdId=$name", "avd.ini.displayname=Android $Api", 'abi.type=x86_64', 'hw.cpu.arch=x86_64', 'hw.cpu.ncore=4',
    "hw.ramSize=$Memory", "hw.lcd.width=$width", "hw.lcd.height=$height", "hw.lcd.density=$Density",
    'hw.keyboard=no', 'hw.mainKeys=no', 'hw.audioInput=yes', 'hw.gpu.enabled=yes', 'hw.gpu.mode=auto',
    'disk.dataPartition.size=8G', "image.sysdir.1=system-images\android-$Api\$Tag\x86_64\", "tag.id=$Tag", "PlayStore.enabled=$playStore",
    'skin.dynamic=yes', "skin.name=$Size", 'skin.path=_no_skin', 'showDeviceFrame=no'
) | Set-Content -Encoding ascii "$avd\config.ini"
@('avd.ini.encoding=UTF-8', "path=$avd", "target=android-$Api") | Set-Content -Encoding ascii "$root\avd\$name.ini"

$env:ANDROID_HOME = $sdk
$env:ANDROID_SDK_ROOT = $sdk
$env:ANDROID_AVD_HOME = "$root\avd"
$port = 5554
while (adb devices | Select-String "emulator-$port") { $port += 2 }
$start = New-Object Diagnostics.ProcessStartInfo "$sdk\emulator\emulator.exe", "-avd $name -port $port -allow-host-audio$(if ($Api -lt 26) { ' -feature -GLDMA' })"
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$emulator = [Diagnostics.Process]::Start($start)

Add-Type -AssemblyName System.Windows.Forms
Add-Type -Namespace Aquilum -Name Window -MemberDefinition @'
public struct Rect { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
'@
$window = $null
while (-not $window -and -not $emulator.HasExited) {
    Start-Sleep -Milliseconds 300
    $window = Get-Process -Name 'qemu-system*' -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like "*:$port" } | Select-Object -First 1
}
if ($emulator.HasExited) { throw "emulator exited with code $($emulator.ExitCode)" }
$work = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$rect = New-Object Aquilum.Window+Rect
[void][Aquilum.Window]::GetWindowRect($window.MainWindowHandle, [ref]$rect)
[void][Aquilum.Window]::SetWindowPos($window.MainWindowHandle, [IntPtr]::Zero, [int]($work.Left + ($work.Width - ($rect.Right - $rect.Left)) / 2), $work.Top, 0, 0, 5)

$env:ANDROID_SERIAL = "emulator-$port"
while (-not $emulator.HasExited -and (adb shell getprop sys.boot_completed 2>$null) -ne '1') { Start-Sleep -Seconds 2 }
if ($emulator.HasExited) { throw "emulator exited with code $($emulator.ExitCode)" }
adb shell cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.threebutton 2>$null | Out-Null
Write-Host "booted: $env:ANDROID_SERIAL"

if ($Install) { & "$PSScriptRoot\run.ps1" -Release -NoBuild }
