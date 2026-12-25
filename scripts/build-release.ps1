[CmdletBinding()]
param([string]$Version = '')

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$cargo = Get-Command cargo -ErrorAction SilentlyContinue
if ($cargo) {
    $cargoExe = $cargo.Source
} else {
    $fallback = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (-not (Test-Path $fallback)) { throw 'cargo.exe was not found on PATH or in %USERPROFILE%\.cargo\bin.' }
    $cargoExe = $fallback
}
if (-not $Version) {
    $manifest = Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw
    if ($manifest -match '(?m)^version\s*=\s*"([^"]+)"') { $Version = $Matches[1] } else { throw 'Could not read package version from Cargo.toml.' }
}

Push-Location $root
try {
    & $cargoExe test --locked
    if ($LASTEXITCODE -ne 0) { throw 'cargo test failed.' }
    & $cargoExe build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed.' }

    $dist = Join-Path $root 'dist'
    New-Item -ItemType Directory -Path $dist -Force | Out-Null

    $name = "glasspaper-native-v$Version-windows-x64"
    $stageRoot = Join-Path $dist 'stage'
    $stage = Join-Path $stageRoot $name
    if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    New-Item -ItemType Directory -Path (Join-Path $stage 'licenses') -Force | Out-Null
    Copy-Item (Join-Path $root 'target\release\glasspaper-native.exe') $stage -Force
    foreach ($doc in 'README.md', 'README.th.md', 'CHANGELOG.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md') {
        Copy-Item (Join-Path $root $doc) $stage -Force
    }
    Copy-Item (Join-Path $root 'assets\Inter-LICENSE.txt') (Join-Path $stage 'licenses') -Force
    if (Test-Path (Join-Path $root 'docs')) {
        Copy-Item (Join-Path $root 'docs') $stage -Recurse -Force
    }
    $zip = Join-Path $dist "$name.zip"
    if (Test-Path $zip) { Remove-Item -LiteralPath $zip -Force }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip

    $iscc = Get-Command iscc -ErrorAction SilentlyContinue
    if (-not $iscc) {
        $candidates = @(
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
            (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
            (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
        )
        $found = $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
        if ($found) { $iscc = Get-Item $found }
    }
    if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) was not found. Install it from https://jrsoftware.org/isinfo.php.' }
    $isccExe = if ($iscc -is [System.Management.Automation.CommandInfo]) { $iscc.Source } else { $iscc.FullName }
    & $isccExe "/DAppVersion=$Version" (Join-Path $root 'installer\glasspaper.iss')
    if ($LASTEXITCODE -ne 0) { throw 'ISCC failed.' }

    $files = @($zip, (Join-Path $dist "GlasspaperNative-Setup-$Version.exe"))
    $lines = foreach ($file in $files) {
        $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $(Split-Path -Leaf $file)"
    }
    Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Value $lines -Encoding ascii

    Write-Host ''
    Get-ChildItem -LiteralPath $dist -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | ForEach-Object {
        "$($_.Name) | $([math]::Round($_.Length / 1MB, 2)) MB"
    }
} finally {
    Pop-Location
}
