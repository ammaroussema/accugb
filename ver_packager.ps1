[CmdletBinding()]
param(
    [string]$Destination = "C:\Users\SBS\Documents\Projects\accugbreleases",
    [switch]$IncludeLinux,
    [switch]$IncludeMac
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$ReleaseScript = Join-Path $ProjectRoot "package-release.ps1"
$CargoManifest = Join-Path $ProjectRoot "Cargo.toml"

if (-not (Test-Path -LiteralPath $ReleaseScript -PathType Leaf)) {
    throw "Release script not found: $ReleaseScript"
}

if (-not (Test-Path -LiteralPath $CargoManifest -PathType Leaf)) {
    throw "Cargo manifest not found: $CargoManifest"
}

$versionMatch = [regex]::Match((Get-Content -LiteralPath $CargoManifest -Raw), '(?m)^version\s*=\s*"([^"]+)"')
if (-not $versionMatch.Success) {
    throw "Could not determine the package version from $CargoManifest"
}
$Version = $versionMatch.Groups[1].Value

# COMMENT-MARKER: explain default vs opt-in release sets here.
$releases = @(
    @{ Profile = "release"; Type = "win64"; RelativeZip = Join-Path "target/release" "accugb-$Version-win64.zip" }
    @{ Profile = "x32"; Type = "win32"; RelativeZip = Join-Path "target/i686-pc-windows-msvc/release" "accugb-$Version-win32.zip" }
    @{ Profile = "arm64"; Type = "winarm64"; RelativeZip = Join-Path "target/aarch64-pc-windows-msvc/release" "accugb-$Version-winarm64.zip" }
)

if ($IncludeLinux) {
    if (-not $IsLinux) {
        Write-Warning "Building linux targets from a non-linux host requires the rust target and a compatible linker installed!"
    }
    $releases += @(
        @{ Profile = "linux64"; Type = "linux-x64"; RelativeZip = Join-Path "target/x86_64-unknown-linux-gnu/release" "accugb-$Version-linux-x64.zip" }
        @{ Profile = "linuxarm64"; Type = "linux-arm64"; RelativeZip = Join-Path "target/aarch64-unknown-linux-gnu/release" "accugb-$Version-linux-arm64.zip" }
    )
}

if ($IncludeMac) {
    $releases += @(
        @{ Profile = "macosx64"; Type = "macos-x64"; RelativeZip = Join-Path "target/x86_64-apple-darwin/release" "accugb-$Version-macos-x64.zip" }
        @{ Profile = "macosarm64"; Type = "macos-arm64"; RelativeZip = Join-Path "target/aarch64-apple-darwin/release" "accugb-$Version-macos-arm64.zip" }
    )
}

New-Item -ItemType Directory -Path $Destination -Force | Out-Null

$Shell = if ($PSVersionTable.PSEdition -eq "Core") {
    if ($IsWindows) { "pwsh.exe" } else { "pwsh" }
} else {
    "powershell.exe"
}

Push-Location -LiteralPath $ProjectRoot
try {
    foreach ($release in $releases) {
        Write-Host "Creating $($release.Type) release..."
        & $Shell -NoProfile -ExecutionPolicy Bypass -File $ReleaseScript -Profile $release.Profile
        if ($LASTEXITCODE -ne 0) {
            throw "package-release.ps1 failed for profile '$($release.Profile)' with exit code $LASTEXITCODE"
        }

        $zipPath = Join-Path $ProjectRoot $release.RelativeZip
        if (-not (Test-Path -LiteralPath $zipPath -PathType Leaf)) {
            throw "Expected archive was not created: $zipPath"
        }

        $destinationPath = Join-Path $Destination (Split-Path -Leaf $zipPath)
        Move-Item -LiteralPath $zipPath -Destination $destinationPath -Force
        Write-Host "Moved: $destinationPath"
    }
}
finally {
    Pop-Location
}

Write-Host "Created all releases in: $Destination"
