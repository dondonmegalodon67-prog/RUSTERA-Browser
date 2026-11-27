# Builds the portable ZIP and the installer from an existing release build.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$built = Join-Path $root 'target/x86_64-pc-windows-msvc/release/rustera-browser.exe'
if (-not (Test-Path $built)) { throw "Release build not found: $built" }

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$app = Join-Path $root 'dist/app'
$portable = Join-Path $root 'dist/portable'
$out = Join-Path $root 'dist/out'
Remove-Item (Join-Path $root 'dist') -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $app, $portable, $out | Out-Null

Copy-Item $built (Join-Path $app 'RUSTERA.Browser.exe')
Copy-Item (Join-Path $root 'README.md'), (Join-Path $root 'CHANGELOG.md'), (Join-Path $root 'THIRD_PARTY_NOTICES.md') $app

# Full license list of the exact dependency versions that were built.
$meta = cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc --manifest-path (Join-Path $root 'Cargo.toml') | ConvertFrom-Json -AsHashtable
$meta.packages | Sort-Object { $_.name } | ForEach-Object { "$($_.name) $($_.version) - $($_.license)" } |
    Set-Content (Join-Path $app 'DEPENDENCY_LICENSES.txt')

Copy-Item (Join-Path $app '*') $portable
Set-Content (Join-Path $portable 'portable.flag') 'Data is stored in the data folder next to the program.'
Copy-Item (Join-Path $app 'RUSTERA.Browser.exe') $out
Compress-Archive -Path (Join-Path $portable '*') -DestinationPath (Join-Path $out "RUSTERA_Browser_${version}_portable_x64.zip")

function Find-Compiler {
    Get-ChildItem "${env:ProgramFiles(x86)}\Inno Setup*\ISCC.exe", "$env:ProgramFiles\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue |
        Select-Object -First 1 -ExpandProperty FullName
}
$iscc = Find-Compiler
if (-not $iscc) {
    choco install innosetup -y --no-progress
    $iscc = Find-Compiler
}
if (-not $iscc) { throw 'Inno Setup compiler (ISCC.exe) not found' }
& $iscc "/DAppVersion=$version" (Join-Path $PSScriptRoot 'rustera.iss')
if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
Get-ChildItem $out
