# Refuses a change that would publish a save, a console file, a program, or a local path.
# Runs on every pull request (see .github/workflows/checks.yml) and can be run by hand:
#   pwsh .github/scripts/check-files.ps1
$ErrorActionPreference = 'Stop'
$problems = @()
$files = git ls-files
foreach ($f in $files) {
    $item = Get-Item -LiteralPath $f -ErrorAction SilentlyContinue
    if (-not $item) { continue }
    $name = $item.Name
    # Names a save, a console file or a build output would have.
    if ($name -match '^(SARC\d+|SAVEDATA.*|sdimg_.*|keystone|param\.sfo|chives\..*|memory\.dat.*)$' -or $name -match '\.(jsav|bak\d*|sav|nsav|sfo|exe|dll|pdb|zip)$') {
        $problems += "${f}: looks like a save, console file or build output"
        continue
    }
    # Content: the first bytes of a save (ASAV, JSAV), a NinjaSaves package (NSAV) or a PS5 param.sfo.
    $head = [byte[]]::new(4)
    $s = [IO.File]::OpenRead($item.FullName)
    try { $n = $s.Read($head, 0, 4) } finally { $s.Dispose() }
    if ($n -eq 4) {
        $magic = [Text.Encoding]::ASCII.GetString($head)
        if ($magic -in 'ASAV', 'JSAV', 'NSAV' -or ($head[0] -eq 0 -and $magic.Substring(1) -eq 'PSF')) {
            $problems += "${f}: holds save data ($magic)"
            continue
        }
    }
    # Size: nothing in this project needs a file above 3 MB.
    if ($item.Length -gt 3MB) { $problems += "${f}: $([math]::Round($item.Length / 1MB, 1)) MB, larger than any file this project needs" }
    # Text files: a Windows user folder or an e-mail address in the source.
    if ($item.Length -lt 3MB -and $name -match '\.(rs|toml|md|txt|cjs|js|json|yml|yaml|ps1)$') {
        $text = [IO.File]::ReadAllText($item.FullName)
        if ($text -match '(?i)[A-Z]:\\{1,2}Users\\{1,2}(?!Public\b)[A-Za-z0-9._-]+') { $problems += "${f}: contains a Windows user folder ($($Matches[0]))" }
        if ($text -match '[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.(com|net|org|nl|de|me|dev|io)\b' -and $f -notmatch '^(LICENSE|CODE_OF_CONDUCT\.md|SECURITY\.md)$') { $problems += "${f}: contains an e-mail address ($($Matches[0]))" }
    }
}
if ($problems) {
    Write-Host "These files must not be committed:"
    $problems | ForEach-Object { Write-Host "  $_" }
    Write-Host "Saves are shared privately with a maintainer, never in the repository. See CONTRIBUTING.md."
    exit 1
}
Write-Host "Checked $($files.Count) files: no saves, programs or personal paths."
