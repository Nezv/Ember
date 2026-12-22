# Windows PowerShell 5.1 and PowerShell 7
param([switch]$CheckOnly)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/..").Path
$release = Join-Path $root 'builds/Workstation'
$exe = Join-Path $release 'tandem.exe'
$apk = Join-Path $release 'Workstation.apk'
$pkg = Join-Path $release 'Ember.zip'
$tool = Join-Path $release 'shell-package.exe'
$remote = Join-Path $env:APPDATA 'AntigravityRemote'
$installed = @("$env:LOCALAPPDATA/Workstation/tandem.exe","$env:LOCALAPPDATA/Shell/tandem.exe") |
    Where-Object {Test-Path -LiteralPath $_} | Select-Object -First 1
foreach ($file in @($exe,$apk,$pkg,$tool,"$remote/config.json")) {
    if (!(Test-Path -LiteralPath $file)) { throw "Missing $file" }
}
if (!$installed) { throw "Install the Workstation Windows setup first." }
if ((Get-Item -LiteralPath $exe).VersionInfo.ProductName -ne 'Workstation') { throw 'Unexpected Windows build' }
foreach ($cmd in 'python','agy','claude','adb') { Get-Command $cmd -ErrorAction Stop | Out-Null }
python -c "import PIL,sqlite3"
if ($LASTEXITCODE) { throw 'Install Pillow with python -m pip install Pillow' }
$phones = @(adb devices | ForEach-Object { if ($_ -match '^([A-Za-z0-9_-]+)\s+device$') { $Matches[1] } })
if ($phones.Count -ne 1) { throw 'Connect one authorized USB phone.' }
$serial=$phones[0]
$headers=@{Authorization="Bearer "+(Get-Content "$remote/config.json" -Raw | ConvertFrom-Json).token}
$bridge=$null
$listeners=@(Get-NetTCPConnection -LocalPort 8766 -State Listen -ErrorAction SilentlyContinue)
if ($listeners.Count) {
    $owners=@($listeners.OwningProcess | Sort-Object -Unique)
    if ($owners.Count -ne 1 -or $listeners.LocalAddress -notcontains '127.0.0.1') {
        throw "Unexpected listeners on port 8766. Left them running."
    }
    $owner=Get-CimInstance Win32_Process -Filter "ProcessId=$($owners[0])"
    if ($owner.ExecutablePath -ne (Get-Command python.exe).Source -or
        $owner.CommandLine.Trim() -notmatch '\s-B(?: -X utf8)? mobile[\\/]bridge\.py$') {
        throw "Another process owns port 8766 (PID $($owners[0])). Left it running."
    }
    $bridge=Get-Process -Id $owners[0]
    $health=Invoke-RestMethod http://127.0.0.1:8766/health -Method Post -Body '{}' -Headers $headers -TimeoutSec 5 -MaximumRedirection 0
    if (!$health.ok) { throw "Existing bridge did not pass its health check." }
    foreach ($module in 'bridge','jobs','conversation','orchestrator','consumption','reports') {
        if ((Get-Item "$PSScriptRoot/$module.py").LastWriteTime -gt $bridge.StartTime) {
            throw "Bridge code changed. After chats and jobs finish, run Stop-Process -Id $($bridge.Id) and retry."
        }
    }
    Write-Host "Reusing healthy Workstation bridge (PID $($bridge.Id))."
}
$apkPath=adb -s $serial shell pm path dev.antigravity.remote | Select-Object -First 1
$phoneCurrent=$false
if ($apkPath -match '^package:(/data/app/[a-zA-Z0-9_./=~-]+/base\.apk)$') {
    $digest=adb -s $serial shell sha256sum $Matches[1]
    $phoneCurrent=($LASTEXITCODE -eq 0 -and ($digest -split '\s+')[0] -eq (Get-FileHash $apk).Hash)
}
$compare=@'
import pathlib,sys,zipfile
root=pathlib.Path(sys.argv[2])
with zipfile.ZipFile(sys.argv[1]) as archive:
    for entry in archive.infolist():
        if entry.is_dir():
            continue
        target=root/entry.filename
        if not target.is_file() or target.read_bytes()!=archive.read(entry):
            sys.exit(1)
'@
python -c $compare $pkg "$HOME/.shell/packages/ember"
$desktopCurrent=($LASTEXITCODE -eq 0 -and (Get-FileHash $exe).Hash -eq (Get-FileHash $installed).Hash)
$running=Get-Process -Name tandem -ErrorAction SilentlyContinue
if (!$desktopCurrent -and $running) {
    throw "Quit Workstation from its tray icon first. Your chats will remain on disk."
}
Write-Host "Desktop current: $desktopCurrent. Phone current: $phoneCurrent."
if ($CheckOnly) { Write-Host "Preflight passed."; exit 0 }
if (!$phoneCurrent) {
    adb -s $serial install -r $apk
    if ($LASTEXITCODE) { throw 'Android update failed. Do not uninstall or clear the paired app.' }
}
if (!$desktopCurrent) {
    $backup=Join-Path $root ("builds/backup-"+(Get-Date -Format yyyyMMdd-HHmmss))
    New-Item -ItemType Directory -Path $backup | Out-Null
    Copy-Item -LiteralPath $installed -Destination $backup
    if (Test-Path "$HOME/.shell/packages/ember") {
        Copy-Item -LiteralPath "$HOME/.shell/packages/ember" -Destination $backup -Recurse
    }
    Copy-Item -LiteralPath $exe -Destination $installed -Force
    & $tool install $pkg
    if ($LASTEXITCODE) { throw "Ember install failed. Backup at $backup" }
    Write-Host "Previous desktop build saved in $backup"
}
Set-Content "$remote/usb-device.txt" -Value $serial -Encoding ascii
adb -s $serial reverse tcp:8766 tcp:8766
if ($LASTEXITCODE) { throw "Could not restore USB forwarding." }
if (!$running) { Start-Process -FilePath $installed }
if (!$bridge) {
    $bridge = Start-Process -PassThru -FilePath (Get-Command python.exe).Source -ArgumentList '-B','-X','utf8','mobile/bridge.py' -WorkingDirectory $root -WindowStyle Hidden
}
for ($i=0;$i -lt 45;$i++) {
    Start-Sleep 1
    if ($bridge.HasExited) { throw "Bridge exited. Run powershell.exe -NoProfile -ExecutionPolicy Bypass -File mobile/start.ps1 for diagnostics." }
    try {
        $check=Invoke-RestMethod http://127.0.0.1:8766/health -Method Post -Body '{}' -Headers $headers -TimeoutSec 2
    } catch { continue }
    if ($check.ok) {
        if (!$check.tailscale -and $i -lt 9) { continue }
        if ($check.tailscale) { Write-Host "Tailscale listener ready." }
        else { Write-Warning "USB ready, waiting for Tailscale on the PC." }
        adb -s $serial shell am start -n dev.antigravity.remote/.Orchestration
        if ($LASTEXITCODE) { throw "Could not open the phone app." }
        Write-Host "Workstation ready."
        exit 0
    }
}
throw "Bridge did not respond. Check mobile/start.ps1 in PowerShell."
