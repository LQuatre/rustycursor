# Builds dist\rustycursor-<version>-x64.zip as rustyfiles expects it, and prints what its list needs.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    cargo build --release -p rustycursor
    if ($LASTEXITCODE) { throw 'the build failed' }
    $meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
    $version = ($meta.packages | Where-Object name -eq 'rustycursor').version
    $stage = Join-Path $root 'dist\stage'
    if (Test-Path $stage) { Remove-Item $stage -Recurse }
    New-Item $stage -ItemType Directory -Force | Out-Null
    Copy-Item (Join-Path $meta.target_directory 'release\rustycursor.exe'), LICENSE, previews\GPL-3.0.txt $stage
    # (the pictures in the program are under the GPL-3.0: their notice and its text go with it)
    Copy-Item previews\README.md (Join-Path $stage 'PREVIEWS.md')
    $readme = [IO.File]::ReadAllText((Join-Path $root 'README.md')).Replace('previews/README.md', 'PREVIEWS.md')
    [IO.File]::WriteAllText((Join-Path $stage 'README.md'), $readme)
    python tools\notices.py (Join-Path $stage 'THIRD-PARTY-NOTICES.txt')
    if ($LASTEXITCODE) { throw 'the notices failed' }
    $zip = Join-Path $root "dist\rustycursor-$version-x64.zip"
    Compress-Archive "$stage\*" $zip -Force
    "zip:    $zip"
    "size:   $((Get-Item $zip).Length)"
    "sha256: $((Get-FileHash $zip -Algorithm SHA256).Hash.ToLower())"
}
finally { Pop-Location }
