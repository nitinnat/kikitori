# Installs or updates Noiverb on Windows, for this user only:   irm <address of this file> | iex
# Removes it and keeps your data and language packs:            & ([scriptblock]::Create((irm <address of this file>))) -Uninstall
# Add -DeleteData to remove them too. $env:NOIVERB_URL names another place holding SHA256SUMS and the app; the desktop
# workflow writes the default, its own repository's releases, into the copy it uploads.
param([switch] $Uninstall, [switch] $DeleteData)

& {
  $ErrorActionPreference = 'Stop'
  $ProgressPreference = 'SilentlyContinue' # the progress bar makes Windows PowerShell download many times slower
  [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
  $url = if ($env:NOIVERB_URL) { $env:NOIVERB_URL } else { '@RELEASES@' }
  $app = Join-Path $env:LOCALAPPDATA 'Noiverb'
  # settings and language packs, then the webview's storage
  $data = (Join-Path $env:APPDATA 'com.nitinnat.noiverb'), (Join-Path $env:LOCALAPPDATA 'com.nitinnat.noiverb')
  $running = { Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith("$app\") } }

  function Close-App {
    & $running | Where-Object MainWindowHandle | ForEach-Object { [void] $_.CloseMainWindow() }
    for ($tries = 0; (& $running) -and $tries -lt 10; $tries++) { Start-Sleep -Milliseconds 500 }
    & $running | Stop-Process -Force
    for ($tries = 0; (& $running) -and $tries -lt 20; $tries++) { Start-Sleep -Milliseconds 500 }
    if (& $running) { throw 'Noiverb is still open. Quit it, then run this again.' }
  }

  if ($Uninstall) {
    Close-App
    # a copy installed elsewhere uses the same data
    if ($DeleteData -and (Get-Process noiverb -ErrorAction SilentlyContinue)) {
      throw 'Another copy of the app is open. Quit it, then run this again. Nothing was removed.'
    }
    $remover = Join-Path $app 'uninstall.exe'
    if (Test-Path $remover) {
      Start-Process $remover -ArgumentList '/S'
      # the uninstaller hands over to a copy of itself and returns at once
      for ($tries = 0; (Test-Path $remover) -and $tries -lt 60; $tries++) { Start-Sleep -Milliseconds 500 }
      if (Test-Path $remover) { throw 'The uninstaller did not finish.' }
    }
    if ($DeleteData) {
      $data | Where-Object { Test-Path $_ } | Remove-Item -Recurse -Force
      return 'Noiverb, its settings and its language packs are removed.'
    }
    return 'Noiverb is removed. Your settings and language packs are kept; -DeleteData removes them.'
  }

  $temp = New-Item -ItemType Directory (Join-Path ([IO.Path]::GetTempPath()) "noiverb-$([guid]::NewGuid())")
  try {
    $sums = Join-Path $temp 'SHA256SUMS'
    Invoke-WebRequest "$url/SHA256SUMS" -OutFile $sums -UseBasicParsing
    $found = Select-String -Path $sums -Pattern '^([0-9a-f]{64})  (Noiverb_[0-9A-Za-z.-]+_x64-setup\.exe)$' | Select-Object -First 1
    if (-not $found) { throw 'That release has no Windows app.' }
    $sum, $file = $found.Matches[0].Groups[1, 2].Value
    $setup = Join-Path $temp $file
    Write-Host "Downloading $file"
    Invoke-WebRequest "$url/$file" -OutFile $setup -UseBasicParsing
    if ((Get-FileHash $setup -Algorithm SHA256).Hash -ne $sum) { throw 'The download does not match its checksum. Nothing was installed.' }
    Close-App
    $done = Start-Process $setup -ArgumentList '/S' -Wait -PassThru
    if ($done.ExitCode) { throw "The installer failed with exit code $($done.ExitCode)." }
  } finally {
    Remove-Item $temp -Recurse -Force
  }
  Start-Process (Join-Path $app 'noiverb.exe')
  'Noiverb is in the Start menu and is opening. Run this again to update it.'
}
