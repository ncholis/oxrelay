# Run after cargo build --release --locked from the repository root.
$ErrorActionPreference = "Stop"
$version = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
$hostTriple = ((rustc -vV | Select-String '^host: ').Line -split ' ')[1]
$stem = "oxrelay-$version-$hostTriple"
$dir = New-Item -ItemType Directory -Path target/dist -Force
$stage = New-Item -ItemType Directory -Path (Join-Path $dir.FullName ("stage-" + [guid]::NewGuid()))
$bundle = New-Item -ItemType Directory -Path (Join-Path $stage.FullName $stem)
Copy-Item -Path LICENSE,README.md,CHANGELOG.md,SECURITY.md,CONTRIBUTING.md,CODE_OF_CONDUCT.md,TRADEMARK.md,SUPPORT.md,docs,examples,assets -Destination $bundle.FullName -Recurse
$name = if ($IsWindows) { "oxrelay.exe" } else { "oxrelay" }
Copy-Item -LiteralPath "target/release/$name" -Destination $bundle.FullName
$exe = Join-Path $bundle.FullName $name
if ((& $exe --version) -ne "oxrelay $version") { throw "Release binary version mismatch" }
if ($IsWindows) {
    $archive = "$stem.zip"
    Compress-Archive -Path $bundle.FullName -DestinationPath (Join-Path $dir.FullName $archive) -Force
} else {
    $archive = "$stem.tar.gz"
    tar czf (Join-Path $dir.FullName $archive) -C $stage.FullName $stem
    if ($LASTEXITCODE -ne 0) { throw "Archive creation failed" }
}
$path = Join-Path $dir.FullName $archive
$checksum = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLower()
"$checksum  $archive" | Set-Content -LiteralPath "$path.sha256" -Encoding ascii
Write-Host "$checksum  $archive"
