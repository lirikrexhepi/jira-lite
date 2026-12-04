& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'lirikrexhepi/jira-lite'
    $asset = 'jira-lite-windows-x64.exe'
    $base = "https://github.com/$repo/releases/latest/download"
    $dir = Join-Path $env:USERPROFILE '.jira-lite\bin'
    $exe = Join-Path $dir 'jira-lite.exe'
    $tmp = Join-Path $dir 'jira-lite.download'
    $sums = Join-Path $dir 'SHA256SUMS.download'

    New-Item -ItemType Directory -Force -Path $dir | Out-Null

    Write-Host "Downloading $asset..."
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset" -OutFile $tmp
    Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $sums

    $line = Get-Content $sums | Where-Object { ($_ -split '\s+')[1] -eq $asset } | Select-Object -First 1
    Remove-Item $sums -Force
    $expected = if ($line) { ($line -split '\s+')[0].ToLower() } else { '' }
    $actual = (Get-FileHash -Algorithm SHA256 -Path $tmp).Hash.ToLower()
    if (-not $expected -or $expected -ne $actual) {
        Remove-Item $tmp -Force
        throw 'Checksum check failed, not installing.'
    }

    Get-ChildItem -Path $dir -Filter '*.old' -ErrorAction SilentlyContinue | ForEach-Object {
        try { Remove-Item $_.FullName -Force -ErrorAction Stop } catch {}
    }
    if (Test-Path $exe) {
        Rename-Item -Path $exe -NewName ("jira-lite.{0}.old" -f [guid]::NewGuid().ToString('N'))
    }
    Move-Item -Path $tmp -Destination $exe

    $version = & $exe --version
    Write-Host "Installed $version to $exe"

    $interactive = [Environment]::UserInteractive -and -not [Console]::IsInputRedirected -and -not $env:JIRA_LITE_NO_LOGIN
    if ($interactive) {
        & $exe status *> $null
        if ($LASTEXITCODE -eq 0) {
            Write-Host 'Already signed in.'
        } else {
            Write-Host ''
            & $exe login
        }
    } else {
        Write-Host "Next: sign in by running this in a terminal: & `"$exe`" login"
    }
}
