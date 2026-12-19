param(
    [string]$Version = "",
    [string]$OutputDir = "release-artifacts"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$repoRoot = Split-Path -Parent $PSScriptRoot

# Read versions from manifests
$tauriConfPath = Join-Path $repoRoot "src-tauri\tauri.conf.json"
$packageJsonPath = Join-Path $repoRoot "package.json"
$cargoTomlPath = Join-Path $repoRoot "src-tauri\Cargo.toml"

if (-not (Test-Path -LiteralPath $tauriConfPath)) {
    throw "Missing src-tauri/tauri.conf.json at $tauriConfPath"
}
if (-not (Test-Path -LiteralPath $packageJsonPath)) {
    throw "Missing package.json at $packageJsonPath"
}
if (-not (Test-Path -LiteralPath $cargoTomlPath)) {
    throw "Missing src-tauri/Cargo.toml at $cargoTomlPath"
}

$tauriConf = Get-Content -LiteralPath $tauriConfPath -Raw | ConvertFrom-Json
$packageJson = Get-Content -LiteralPath $packageJsonPath -Raw | ConvertFrom-Json
$cargoToml = Get-Content -LiteralPath $cargoTomlPath -Raw

$tauriVersion = [string]$tauriConf.version
$packageVersion = [string]$packageJson.version

$cargoVersionMatch = [regex]::Match($cargoToml, '(?ms)^\[package\]\s.*?^version\s*=\s*"([^"]+)"')
if (-not $cargoVersionMatch.Success) {
    throw "Could not parse [package] version from $cargoTomlPath"
}
$cargoVersion = $cargoVersionMatch.Groups[1].Value

# Resolve target semver (treat empty/whitespace -Version identically to omitted)
if ([string]::IsNullOrWhiteSpace($Version)) {
    $semver = $tauriVersion.Trim()
} else {
    $semver = $Version.Trim().TrimStart('v', 'V')
}

if ([string]::IsNullOrWhiteSpace($semver)) {
    throw "Resolved release version is empty."
}

# Verify zero version drift across all 3 manifests
if ($tauriVersion -ne $semver) {
    throw "Version mismatch: target '$semver' != src-tauri/tauri.conf.json '$tauriVersion'"
}
if ($packageVersion -ne $semver) {
    throw "Version mismatch: target '$semver' != package.json '$packageVersion'"
}
if ($cargoVersion -ne $semver) {
    throw "Version mismatch: target '$semver' != src-tauri/Cargo.toml '$cargoVersion'"
}

# Locate required build & notice inputs
$exePath = Join-Path $repoRoot "src-tauri\target\release\renamify.exe"
$nsisDir = Join-Path $repoRoot "src-tauri\target\release\bundle\nsis"
$licensePath = Join-Path $repoRoot "LICENSE"
$noticesPath = Join-Path $repoRoot "THIRD_PARTY_NOTICES.md"

foreach ($required in @($exePath, $licensePath, $noticesPath)) {
    if (-not (Test-Path -LiteralPath $required)) {
        throw "Required release input not found: $required"
    }
}

if (-not (Test-Path -LiteralPath $nsisDir)) {
    throw "NSIS bundle directory not found: $nsisDir. Run 'npm run tauri build' first."
}

$nsisCandidates = @(Get-ChildItem -LiteralPath $nsisDir -Filter "*$semver*setup*.exe" -File)
if ($nsisCandidates.Count -eq 0) {
    $nsisCandidates = @(Get-ChildItem -LiteralPath $nsisDir -Filter "*.exe" -File)
}
if ($nsisCandidates.Count -ne 1) {
    throw "Expected exactly 1 NSIS installer .exe in $nsisDir, found $($nsisCandidates.Count)."
}
$nsisSource = $nsisCandidates[0].FullName

# Prepare clean staging output directory
$outputPath = if ([System.IO.Path]::IsPathRooted($OutputDir)) {
    $OutputDir
} else {
    Join-Path $repoRoot $OutputDir
}

if (Test-Path -LiteralPath $outputPath) {
    Remove-Item -LiteralPath $outputPath -Recurse -Force
}
New-Item -ItemType Directory -Path $outputPath -Force | Out-Null

# 1. Copy & normalize NSIS installer filename
$nsisFileName = "Renamify-$semver-windows-x64-setup.exe"
$nsisDest = Join-Path $outputPath $nsisFileName
Copy-Item -LiteralPath $nsisSource -Destination $nsisDest -Force

# 2. Build Portable ZIP (renamify.exe + LICENSE + THIRD_PARTY_NOTICES.md)
$portableFileName = "Renamify-$semver-windows-x64-portable.zip"
$portableDest = Join-Path $outputPath $portableFileName
$portableStaging = Join-Path $outputPath "_portable_staging"

New-Item -ItemType Directory -Path $portableStaging -Force | Out-Null
try {
    Copy-Item -LiteralPath $exePath -Destination (Join-Path $portableStaging "renamify.exe") -Force
    Copy-Item -LiteralPath $licensePath -Destination (Join-Path $portableStaging "LICENSE") -Force
    Copy-Item -LiteralPath $noticesPath -Destination (Join-Path $portableStaging "THIRD_PARTY_NOTICES.md") -Force

    Compress-Archive -Path (Join-Path $portableStaging "*") -DestinationPath $portableDest -CompressionLevel Optimal -Force
} finally {
    if (Test-Path -LiteralPath $portableStaging) {
        Remove-Item -LiteralPath $portableStaging -Recurse -Force
    }
}

# 3. Generate SHA256SUMS.txt (lowercase hex + two spaces + filename, UTF-8 no BOM, LF)
$artifactFiles = @(
    Get-Item -LiteralPath $portableDest
    Get-Item -LiteralPath $nsisDest
) | Sort-Object Name

$checksumLines = New-Object System.Collections.Generic.List[string]
$summaryRows = New-Object System.Collections.Generic.List[object]

foreach ($file in $artifactFiles) {
    $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $checksumLines.Add("$hash  $($file.Name)")
    $summaryRows.Add([PSCustomObject]@{
        File   = $file.Name
        Bytes  = $file.Length
        SHA256 = $hash
    })
}

$checksumPath = Join-Path $outputPath "SHA256SUMS.txt"
$checksumContent = ($checksumLines -join "`n") + "`n"
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($checksumPath, $checksumContent, $utf8NoBom)

Write-Host "Packaged Renamify v$semver into $outputPath"
$summaryRows | Format-Table -AutoSize
