param(
    [string[]]$Abi = @('arm64-v8a'),
    [string]$Work = "$PSScriptRoot\..\..\..\.artifacts\engine"
)

$ErrorActionPreference = 'Continue'
. "$PSScriptRoot\env.ps1"

$android = Split-Path $PSScriptRoot
$llvm = "$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\bin"
function Assert-Step($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed" } }

New-Item -ItemType Directory -Force $Work | Out-Null
foreach ($source in @(('onnxruntime', 'microsoft/onnxruntime', 'v1.28.2'), ('sherpa-onnx', 'k2-fsa/sherpa-onnx', 'v2.0.3'))) {
    if (-not (Test-Path "$Work\$($source[0])")) {
        git clone --quiet --depth 1 --branch $source[2] "https://github.com/$($source[1])" "$Work\$($source[0])"
        Assert-Step "clone $($source[0])"
    }
    git -C "$Work\$($source[0])" fetch --quiet --depth 1 origin "refs/tags/$($source[2]):refs/tags/$($source[2])"
    git -C "$Work\$($source[0])" checkout --quiet $source[2]
    Assert-Step "checkout $($source[0])"
}
if (-not (Test-Path "$Work\venv")) {
    python -m venv "$Work\venv"
    & "$Work\venv\Scripts\pip.exe" install --quiet cmake==3.31.10 ninja
    Assert-Step 'venv'
}
$env:PATH = "$Work\venv\Scripts;$env:PATH"

$names = [regex]::Matches((Get-Content -Raw "$android\..\core\src\speech\engine\api.rs"), 'SherpaOnnx\w+') | ForEach-Object Value | Sort-Object -Unique
"{`n  global:`n$(($names | ForEach-Object { "    $_;" }) -join "`n")`n  local: *;`n};" | Set-Content -Encoding ascii "$Work\exports.map"

foreach ($a in $Abi) {
    $ort = "$Work\build\ort-$a"
    $sherpa = "$Work\build\sherpa-$a"
    python "$Work\onnxruntime\tools\ci_build\build.py" --build_dir $ort --config MinSizeRel --update --build --parallel --skip_tests --skip_submodule_sync --build_shared_lib --cmake_generator Ninja --android --android_sdk_path $env:ANDROID_HOME --android_ndk_path $env:ANDROID_NDK_HOME --android_abi $a --android_api 23 --minimal_build --disable_ml_ops --disable_rtti --include_ops_by_config "$PSScriptRoot\operators.config" --enable_reduced_operator_type_support --cmake_extra_defines onnxruntime_BUILD_UNIT_TESTS=OFF
    Assert-Step "onnxruntime $a"

    $env:SHERPA_ONNXRUNTIME_LIB_DIR = "$ort\MinSizeRel"
    $env:SHERPA_ONNXRUNTIME_INCLUDE_DIR = "$Work\onnxruntime\include\onnxruntime\core\session"
    $off = 'TTS', 'SPEAKER_DIARIZATION', 'PORTAUDIO', 'WEBSOCKET', 'BINARY', 'JNI', 'TESTS', 'PYTHON', 'CHECK' | ForEach-Object { "-DSHERPA_ONNX_ENABLE_$_=OFF" }
    cmake -S "$Work\sherpa-onnx" -B $sherpa -G Ninja "-DCMAKE_TOOLCHAIN_FILE=$env:ANDROID_NDK_HOME\build\cmake\android.toolchain.cmake" "-DANDROID_ABI=$a" -DANDROID_PLATFORM=android-23 -DCMAKE_BUILD_TYPE=MinSizeRel -DBUILD_SHARED_LIBS=OFF -DSHERPA_ONNX_ENABLE_C_API=ON -DSHERPA_ONNX_BUILD_C_API_EXAMPLES=OFF @off
    cmake --build $sherpa --target sherpa-onnx-c-api
    Assert-Step "sherpa-onnx $a"

    $archives = Get-ChildItem $sherpa, "$ort\MinSizeRel" -Recurse -Filter *.a | Where-Object Name -notmatch 'gtest|gmock|test|mocked' | ForEach-Object FullName
    $target = @{ 'arm64-v8a' = 'aarch64-linux-android'; 'armeabi-v7a' = 'armv7a-linux-androideabi'; 'x86_64' = 'x86_64-linux-android' }[$a]
    New-Item -ItemType Directory -Force "$android\engine\$a" | Out-Null
    & "$llvm\clang++.exe" "--target=${target}23" -shared -o "$android\engine\$a\libsherpa-onnx-c-api.so" -static-libstdc++ -s '-Wl,--gc-sections' "-Wl,--version-script=$Work\exports.map" '-Wl,-z,max-page-size=16384' '-Wl,--no-undefined' ($names | ForEach-Object { "-Wl,-u,$_" }) '-Wl,--start-group' $archives '-Wl,--end-group' -llog -landroid -lm -ldl
    Assert-Step "link $a"
    Get-Item "$android\engine\$a\libsherpa-onnx-c-api.so"
}
