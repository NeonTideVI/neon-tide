# Packages a built Neon Tide into the files of a release, in the folder `dist`:
#   NeonTide-<version>.zip   NeonTide.exe, README.md, LICENSE.txt, THIRD-PARTY-LICENSES.txt,
#                            VEHICLE-PICTURE-CREDITS.txt, WEAPON-PICTURE-CREDITS.txt, ICON-CREDITS.txt
#   NeonTide.exe.sha256      the SHA-256 of NeonTide.exe
#   latest.txt               what the in-app updater reads (version, zip, sha256)
#   notes.md                 this version's section of CHANGELOG.md, for the release page
#
#   pwsh packaging/package.ps1 -Exe <path to the built exe>
#
# Run from the repository root. The release workflow (.github/workflows/release.yml) runs it;
# anyone can run it locally to see exactly what a release contains. Needs PowerShell 7 and Node.js.
param([Parameter(Mandatory = $true)][string]$Exe)
$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding($false)

$version = (Select-String -Path neon-save-editor/Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
if (-not $version) { throw 'No version in neon-save-editor/Cargo.toml' }

# This version's changes: its section of CHANGELOG.md, which must exist.
$changelog = [IO.File]::ReadAllText((Resolve-Path CHANGELOG.md), $utf8).Replace("`r`n", "`n")
$mark = "## New in $version`n"
$at = $changelog.IndexOf($mark)
if ($at -lt 0) { throw "CHANGELOG.md has no section '## New in $version'" }
$next = $changelog.IndexOf("`n## New in ", $at + $mark.Length)
$section = $(if ($next -lt 0) { $changelog.Substring($at) } else { $changelog.Substring($at, $next - $at) }).TrimEnd()
$history = $changelog.Substring($at).TrimEnd()

$dist = Join-Path (Get-Location) 'dist'
if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
$files = Join-Path $dist 'files'
New-Item -ItemType Directory $files | Out-Null

Copy-Item $Exe (Join-Path $files 'NeonTide.exe')
$hash = (Get-FileHash (Join-Path $files 'NeonTide.exe') -Algorithm SHA256).Hash.ToUpperInvariant()
$readme = [IO.File]::ReadAllText((Resolve-Path packaging/README.md), $utf8).Replace("`r`n", "`n")
$readme = $readme.Replace('{{CHANGES}}', $history).Replace('{{SHA256}}', $hash)
[IO.File]::WriteAllText((Join-Path $files 'README.md'), $readme, $utf8)
Copy-Item LICENSE (Join-Path $files 'LICENSE.txt')
Copy-Item assets/vehicles/_credits.txt (Join-Path $files 'VEHICLE-PICTURE-CREDITS.txt')
Copy-Item assets/weapons/_credits.txt (Join-Path $files 'WEAPON-PICTURE-CREDITS.txt')
Copy-Item assets/icons/_credits.txt (Join-Path $files 'ICON-CREDITS.txt')
node packaging/third-party-licenses.cjs (Join-Path $files 'THIRD-PARTY-LICENSES.txt')
if ($LASTEXITCODE -ne 0) { throw 'third-party-licenses.cjs failed' }

$zip = "NeonTide-$version.zip"
Compress-Archive -Path (Join-Path $files '*') -DestinationPath (Join-Path $dist $zip) -CompressionLevel Optimal
[IO.File]::WriteAllText((Join-Path $dist 'NeonTide.exe.sha256'), $hash, $utf8)
[IO.File]::WriteAllText((Join-Path $dist 'latest.txt'), "version=$version`nzip=$zip`nsha256=$($hash.ToLowerInvariant())`n", $utf8)
$download = @"
### Download

1. Under **Assets** below, click **$zip**.
2. Unzip it and run **NeonTide.exe**. Nothing to install.

Windows 10 or 11, 64-bit. The step-by-step guide for getting your save off the PS5 is on <https://neontidevi.netlify.app>. ``latest.txt`` and ``NeonTide.exe.sha256`` are for the built-in update check and for checking the file.

---

"@
[IO.File]::WriteAllText((Join-Path $dist 'notes.md'), $download.Replace("`r`n", "`n").TrimEnd() + "`n`n" + $section + "`n`n**SHA-256 of NeonTide.exe:** ``$hash```n", $utf8)

if ($env:GITHUB_OUTPUT) { "version=$version" | Out-File -Append -Encoding utf8 -FilePath $env:GITHUB_OUTPUT }
"Neon Tide $version"
"zip    dist/$zip"
"sha256 $hash"
