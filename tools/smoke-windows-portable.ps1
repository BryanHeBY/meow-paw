param([Parameter(Mandatory)][string]$Archive,[Parameter(Mandatory)][string]$ProductCommit)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -cne 'BryanHeBY/meow-paw' -or
    $env:GITHUB_REF -cnotmatch '^refs/heads/test/paw-windows-portable-' -or
    $env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw 'Only hosted x64 Windows validation refs may run this fixture.'
}
if ($ProductCommit -cne '8613dabfe7f1c14b3623081c782dcc7353ab4987') { throw 'Wrong product revision.' }
$root = Join-Path $env:RUNNER_TEMP ('paw-portable-smoke-' + [guid]::NewGuid().ToString('N'))
$empty = Join-Path $root 'config'
$package = Join-Path $root 'portable'
New-Item -ItemType Directory -Path $empty, $package | Out-Null
Expand-Archive -LiteralPath $Archive -DestinationPath $package
$manifest = Get-Content -LiteralPath (Join-Path $package 'manifest.json') -Raw | ConvertFrom-Json
if ($manifest.provenance.paw_commit -cne $ProductCommit) { throw 'Package/source binding mismatch.' }
$appPath = Join-Path $package 'meow-paw.exe'
$corePath = Join-Path $package 'meow.exe'
foreach ($path in @($appPath, $corePath)) {
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw 'Expected adjacent packaged executables.' }
    $item = Get-Item -LiteralPath $path
    if ($item.LinkType) { throw 'Unexpected executable link.' }
    $entry = $manifest.files.PSObject.Properties[$item.Name].Value
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($entry.sha256 -cne $hash) { throw 'Package payload SHA-256 mismatch.' }
    Write-Host ('VERIFIED portable payload digest {0} {1}' -f $item.Name, $hash)
}
if (@(Get-Process -Name 'meow-paw','meow' -ErrorAction SilentlyContinue).Count -ne 0) {
    throw 'A clean runner must not have Paw or Meow running already.'
}
$session = ([System.Diagnostics.Process]::GetCurrentProcess()).SessionId
if (@(Get-Process -Name explorer -ErrorAction SilentlyContinue | Where-Object SessionId -EQ $session).Count -eq 0) {
    throw 'An interactive Windows shell session is required.'
}
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
# Only gate first launch here. A separate Explorer-sensitive tray acceptance
# remains necessary; no tray/shell/network/proxy mutation is performed here.
$oldLocal = $env:LOCALAPPDATA
$oldRoam = $env:APPDATA
$oldMeow = $env:MEOW_BIN
$app = $null
try {
    $env:LOCALAPPDATA = $empty
    $env:APPDATA = $empty
    Remove-Item Env:MEOW_BIN -ErrorAction SilentlyContinue
    $app = Start-Process -FilePath $appPath -WorkingDirectory $package -ArgumentList '--no-preferences','--no-tray','--no-start','--locale','en' -PassThru
    $visible = $false
    $deadline = [DateTime]::UtcNow.AddSeconds(45)
    do {
        $app.Refresh()
        if ($app.HasExited) { throw "Paw exited before first launch: $($app.ExitCode)" }
        if ($app.Path -cne $appPath -or $app.SessionId -ne $session) { throw 'Unexpected process identity.' }
        if ($app.MainWindowHandle) {
            $element = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
            if ($element.Current.ProcessId -ne $app.Id) { throw 'Unexpected window ownership.' }
            $visible = !$element.Current.IsOffscreen
        }
        if (!$visible) { Start-Sleep -Milliseconds 330 }
    } while (!$visible -and [DateTime]::UtcNow -lt $deadline)
    if (!$visible) { throw 'Owned native window never became visible.' }
    Write-Host 'VERIFIED adjacent clean-profile portable package reached a real Windows desktop window'
    if (Get-Process -Name meow -ErrorAction SilentlyContinue) { throw 'First launch unexpectedly started the core.' }
    if (!$app.CloseMainWindow()) { throw 'Paw did not accept ordinary window close.' }
    if (!$app.WaitForExit(15000) -or $app.ExitCode -ne 0) { throw 'Portable process did not exit cleanly.' }
    if (Get-Process -Name meow -ErrorAction SilentlyContinue) { throw 'Core remained after first-launch exit.' }
    Write-Host 'VERIFIED native window close exited without starting a core'
} finally {
    $env:LOCALAPPDATA = $oldLocal
    $env:APPDATA = $oldRoam
    $env:MEOW_BIN = $oldMeow
    if ($app -and !$app.HasExited) { Stop-Process -Id $app.Id }
}
