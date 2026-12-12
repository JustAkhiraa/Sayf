& {
    $ErrorActionPreference = 'Stop'
    if (-not [Environment]::Is64BitOperatingSystem) { throw 'Sayf requires 64-bit Windows.' }
    $base = 'https://github.com/JustAkhiraa/Sayf/releases'
    $bin = Join-Path $env:LOCALAPPDATA 'Sayf\bin'
    $temp = Join-Path $bin ([guid]::NewGuid().ToString())
    New-Item -ItemType Directory -Force -Path $temp | Out-Null
    try {
        $sums = Invoke-RestMethod "$base/latest/download/SHA256SUMS" -TimeoutSec 30
        if ($sums -is [byte[]]) { $sums = [Text.Encoding]::UTF8.GetString($sums) }
        if ($sums -notmatch '(?m)^([a-fA-F0-9]{64})\s+(sayf-(\d+\.\d+\.\d+)-windows-amd64\.zip)\s*$') {
            throw 'Windows archive missing from SHA256SUMS.'
        }
        $digest, $archive, $version = $Matches[1], $Matches[2], $Matches[3]
        if ($env:SAYF_CURRENT_VERSION -and [version]$version -le [version]$env:SAYF_CURRENT_VERSION) {
            Write-Host "Sayf $env:SAYF_CURRENT_VERSION est a jour."
            return
        }
        $zip = Join-Path $temp $archive
        Invoke-WebRequest -UseBasicParsing "$base/download/v$version/$archive" -OutFile $zip -TimeoutSec 120
        if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $digest) { throw 'SHA-256 mismatch.' }
        Expand-Archive -LiteralPath $zip -DestinationPath $temp
        $dir = Join-Path $temp ([IO.Path]::GetFileNameWithoutExtension($archive))
        $check = & (Join-Path $dir 'sf.exe') --version
        if ($LASTEXITCODE -ne 0 -or ($check -split ' ')[-1] -ne $version) { throw 'Invalid Sayf version.' }
        $moved = @()
        $placed = @()
        try {
            foreach ($exe in 'sf.exe','sayf.exe') {
                $dest = Join-Path $bin $exe
                if (Test-Path -LiteralPath $dest) {
                    Move-Item -LiteralPath $dest -Destination (Join-Path $temp "$exe.old")
                    $moved += $exe
                }
                Move-Item -LiteralPath (Join-Path $dir $exe) -Destination $dest
                $placed += $exe
            }
        } catch {
            foreach ($exe in $placed) { Remove-Item -LiteralPath (Join-Path $bin $exe) }
            foreach ($exe in $moved) { Move-Item -LiteralPath (Join-Path $temp "$exe.old") -Destination (Join-Path $bin $exe) }
            throw
        }
        [IO.File]::WriteAllText((Join-Path $bin '.sayf-managed'), $version)
        if (-not $env:SAYF_CURRENT_VERSION) {
            $old = [Environment]::GetEnvironmentVariable('Path', 'User')
            $paths = @($old -split ';' | Where-Object { $_ -and $_ -ne $bin })
            [Environment]::SetEnvironmentVariable('Path', (@($bin) + $paths -join ';'), 'User')
            $env:Path = "$bin;$env:Path"
        }
        Write-Host "Sayf $version installe. Lancez sf."
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }
}
