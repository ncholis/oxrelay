# Install oxrelay on Windows:
#   irm https://raw.githubusercontent.com/oxcorp-id/oxrelay/main/install.ps1 | iex
# Optional: $env:OXRELAY_VERSION = "2.0.0-rc.3", $env:OXRELAY_INSTALL_DIR = "D:\tools", $env:OXRELAY_NO_PATH = "1"
& {
    $ErrorActionPreference = "Stop"
    $ProgressPreference = "SilentlyContinue"
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $releases = "https://github.com/oxcorp-id/oxrelay/releases"

    $version = $env:OXRELAY_VERSION -replace '^v', ''
    if (-not $version) {
        # shortcut: takes the newest release including previews, use /releases/latest once 2.0.0 is stable
        $newest = Invoke-RestMethod -UseBasicParsing "https://api.github.com/repos/oxcorp-id/oxrelay/releases?per_page=1"
        $version = @($newest)[0].tag_name -replace '^v', ''
    }
    if ($version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$') { throw "Unexpected oxrelay version '$version'" }

    $dir = if ($env:OXRELAY_INSTALL_DIR) { $env:OXRELAY_INSTALL_DIR } else { Join-Path $HOME ".local\bin" }
    $dir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($dir)
    $stem = "oxrelay-$version-x86_64-pc-windows-msvc"
    $temp = Join-Path ([IO.Path]::GetTempPath()) ("oxrelay-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $temp | Out-Null
    try {
        $zip = Join-Path $temp "$stem.zip"
        Write-Host "Downloading oxrelay $version"
        Invoke-WebRequest -UseBasicParsing "$releases/download/v$version/$stem.zip" -OutFile $zip
        Invoke-WebRequest -UseBasicParsing "$releases/download/v$version/$stem.zip.sha256" -OutFile "$zip.sha256"
        $expected = ((Get-Content -LiteralPath "$zip.sha256" -Raw).Trim() -split '\s+')[0]
        $actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
        if ($expected -ne $actual) { throw "Checksum mismatch. Nothing was installed." }
        Expand-Archive -LiteralPath $zip -DestinationPath $temp
        $new = Join-Path $temp "$stem\oxrelay.exe"
        if ((& $new --version) -ne "oxrelay $version") { throw "The downloaded program did not run. Nothing was installed." }

        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        $exe = Join-Path $dir "oxrelay.exe"
        if (Test-Path -LiteralPath $exe) {
            # Windows can rename a running program but not overwrite it
            Remove-Item -LiteralPath "$exe.old" -Force -ErrorAction SilentlyContinue
            $old = if (Test-Path -LiteralPath "$exe.old") { "$exe.$([guid]::NewGuid()).old" } else { "$exe.old" }
            Move-Item -LiteralPath $exe -Destination $old
            try { Copy-Item -LiteralPath $new -Destination $exe } catch { Move-Item -LiteralPath $old -Destination $exe -Force; throw }
        } else {
            Copy-Item -LiteralPath $new -Destination $exe
        }
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }
    Write-Host "Installed oxrelay $version at $exe"

    if (-not $env:OXRELAY_NO_PATH) {
        # Read the raw value so entries such as %USERPROFILE% are not expanded
        $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Environment", $true)
        try {
            $path = [string]$key.GetValue("Path", "", "DoNotExpandEnvironmentNames")
            $entries = @($path -split ';' | Where-Object { $_ })
            $known = $entries | ForEach-Object { [Environment]::ExpandEnvironmentVariables($_).TrimEnd('\') }
            if ($known -notcontains $dir.TrimEnd('\')) {
                $key.SetValue("Path", (($entries + $dir) -join ';'), "ExpandString")
                # Clearing an unused variable makes Windows announce the change to new programs
                [Environment]::SetEnvironmentVariable("OXRELAY_PATH_CHANGED", $null, "User")
                Write-Host "Added $dir to your PATH. Restart open terminals and assistants to use it."
            }
        } finally { $key.Close() }
        if (($env:Path -split ';') -notcontains $dir) { $env:Path = "$env:Path;$dir" }
        $found = (Get-Command oxrelay -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1).Source
        if ($found -and $found -ne $exe) { Write-Host "Note: another oxrelay comes first on your PATH: $found" }
    }
}
