# Run with PowerShell 7 from a checkout or an extracted release.
param([string]$Binary)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (!$Binary) {
    $name = if ($IsWindows) { "oxrelay.exe" } else { "oxrelay" }
    $Binary = Join-Path $root $name
    if (!(Test-Path -LiteralPath $Binary -PathType Leaf)) {
        $Binary = Join-Path $root "target/release/$name"
    }
}
$exe = (Resolve-Path -LiteralPath $Binary).Path
$tempRoot = [IO.Path]::GetTempPath()
if ($IsMacOS) {
    Push-Location -LiteralPath $tempRoot
    try { $tempRoot = & /bin/pwd -P } finally { Pop-Location }
}
$demo = New-Item -ItemType Directory -Path (Join-Path $tempRoot ("oxrelay-" + [guid]::NewGuid()))
$sim = New-Item -ItemType Directory -Path (Join-Path $demo.FullName "home")
$repo = New-Item -ItemType Directory -Path (Join-Path $demo.FullName "sample")
function Invoke-OxrelayDemo {
    Write-Host ("`n> oxrelay " + ($args -join " ")) -ForegroundColor Yellow
    $output = & $exe --home $sim.FullName @args
    if ($LASTEXITCODE -ne 0) { throw "Demo step failed" }
    $output | Out-Host
    $script:stepOutput = $output -join " "
}
Push-Location -LiteralPath $repo.FullName
try {
    Invoke-OxrelayDemo setup --profile personal --yes
    Invoke-OxrelayDemo project add . --profile personal --brand sample --yes
    Invoke-OxrelayDemo registry add (Join-Path $PSScriptRoot "review-notes") --profile personal --yes
    Invoke-OxrelayDemo skill sync review-notes --profile personal --target both --dry-run
    Invoke-OxrelayDemo skill sync review-notes --profile personal --target both --yes
    if ($script:stepOutput -notmatch 'rollback (tx-\S+)') { throw "Missing rollback ID" }
    $tx = $Matches[1]
    Invoke-OxrelayDemo doctor --profile personal
    Invoke-OxrelayDemo handoff capture --done "Reviewed the sample skill" --next "Check the test plan" --yes
    Invoke-OxrelayDemo handoff resume
    Invoke-OxrelayDemo rollback $tx --yes
    Invoke-OxrelayDemo privacy audit
} finally {
    Pop-Location
    Write-Host "Disposable demo files in $($demo.FullName)"
}
