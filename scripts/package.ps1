# Build the single executable used by setup and the GitHub updater.
param(
    [ValidateSet('auto', 'x64', 'arm64')]
    [string]$Arch = 'auto',
    [string]$SpeechWheel = $env:BUADIVE_EMBED_SPEECH_WHL,
    [int]$Jobs = 2
)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if ($Arch -eq 'auto') {
        if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq [System.Runtime.InteropServices.Architecture]::Arm64) {
            $Arch = 'arm64'
        } else {
            $Arch = 'x64'
        }
    }

    if ($Arch -eq 'arm64') {
        $target = 'aarch64-pc-windows-msvc'
        $setupName = 'BUA-Dive-Setup-arm64.exe'
        $expectedMachine = 0xAA64
        # Snapdragon X (Qualcomm Oryon ARMv8.7-A) + static CRT; explicitly avoids SVE/SVE2.
        $targetFeatures = '+crt-static,+neon,+crc,+lse,+rdm,+rcpc,+dotprod,+fp16,+i8mm,+bf16'
        if ($SpeechWheel) {
            $env:BUADIVE_EMBED_SPEECH_WHL = (Resolve-Path -LiteralPath $SpeechWheel).Path
            Write-Host "Embedding Windows ARM64 speech runtime: $env:BUADIVE_EMBED_SPEECH_WHL"
        }
    } else {
        $target = 'x86_64-pc-windows-msvc'
        $setupName = 'BUA-Dive-Setup.exe'
        $expectedMachine = 0x8664
        $targetFeatures = '+crt-static'
    }

    Write-Host "Building BUA Dive for $Arch ($target) with target-feature=$targetFeatures"
    cargo rustc --locked --release --target $target -p buadive-app --bin buadive -j $Jobs -- -C "target-feature=$targetFeatures"
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }

    $app = Join-Path $PWD "target\$target\release\buadive.exe"
    $releaseDir = Join-Path $PWD 'target\release'
    New-Item -ItemType Directory -Path $releaseDir -Force | Out-Null
    $setup = Join-Path $releaseDir $setupName
    Copy-Item -LiteralPath $app -Destination $setup -Force

    # Verify PE COFF Machine header matches target architecture
    $bytes = [System.IO.File]::ReadAllBytes($setup)
    $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
    $machine = [BitConverter]::ToUInt16($bytes, $peOffset + 4)
    Write-Host ("PE machine for {0}: 0x{1:X4} (expected 0x{2:X4})" -f $setupName, $machine, $expectedMachine)
    if ($machine -ne $expectedMachine) {
        throw ("Unexpected PE machine 0x{0:X4} for {1}" -f $machine, $setupName)
    }

    & $setup --version
    if ($LASTEXITCODE -ne 0) { throw 'Installer version check failed' }
    Get-FileHash -LiteralPath $setup -Algorithm SHA256
} finally {
    Pop-Location
}
