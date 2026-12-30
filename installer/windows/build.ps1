# Builds Mimiq and its installer: target/installer/Mimiq_<version>_setup.exe.
# With -Arm64, as for the releases, it also holds the app built for ARM PCs. That takes LLVM and
# Visual Studio's C++ tools for ARM64.
# NSIS is downloaded the first time, next to it.
param([switch]$Arm64)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$root = Split-Path (Split-Path $PSScriptRoot)
# NSIS only knows backslashes.
$out = Join-Path $root 'target\installer'
New-Item -ItemType Directory -Force $out | Out-Null

$nsisVersion = '3.11'
$nsisHash = 'C7D27F780DDB6CFFB4730138CD1591E841F4B7EDB155856901CDF5F214394FA1'
$makensis = Join-Path $out "nsis-$nsisVersion/makensis.exe"
if (-not (Test-Path $makensis)) {
    $zip = Join-Path $out 'nsis.zip'
    Invoke-WebRequest "https://github.com/tauri-apps/binary-releases/releases/download/nsis-$nsisVersion/nsis-$nsisVersion.zip" -OutFile $zip
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $nsisHash) {
        Remove-Item $zip
        throw 'The NSIS download is not the one expected.'
    }
    Expand-Archive $zip $out -Force
    Remove-Item $zip
}

$x64Target = 'x86_64-pc-windows-msvc'
$arm64Target = 'aarch64-pc-windows-msvc'
$targets = @($x64Target) + @(if ($Arm64) { $arm64Target })

Push-Location $root
try {
    rustup target add $targets
    # Statically linked to the C runtime: Windows doesn't come with it. Built apart, so as not to
    # rebuild everything when going back to `cargo build`.
    $options = foreach ($target in $targets) {
        '--target', $target
        '--config', "target.$target.rustflags=['-C', 'target-feature=+crt-static']"
    }
    cargo build --release --locked --package mimiq --target-dir "$out/build" $options
    $metadata = cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
}
finally {
    Pop-Location
}
$version = ($metadata.packages | Where-Object name -eq 'mimiq').version
$installer = Join-Path $out "Mimiq_${version}_setup.exe"
$defines = "/DVERSION=$version", "/DOUT=$installer", "/DEXE=$out\build\$x64Target\release\mimiq.exe"
if ($Arm64) {
    $defines += "/DEXE_ARM64=$out\build\$arm64Target\release\mimiq.exe"
}
& $makensis /V2 $defines (Join-Path $PSScriptRoot 'mimiq.nsi')
Write-Output $installer
