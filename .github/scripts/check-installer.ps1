# Installs the app on Windows as one person does, opens it, saves an image and removes it.
param(
    [Parameter(Mandatory)] [string] $Installer,
    [Parameter(Mandatory)] [string] $Output
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms

$product = 'Federated Guild'
$programFile = 'federated-guild.exe'
$identifier = 'org.opengrimoire.guild'
$folder = Join-Path $env:LOCALAPPDATA $product
$data = Join-Path $env:LOCALAPPDATA $identifier
$program = Join-Path $folder $programFile
$remover = Join-Path $folder 'uninstall.exe'
$removeKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$product"
$shortcuts = @(
    (Join-Path ([Environment]::GetFolderPath('Programs')) "$product.lnk"),
    (Join-Path ([Environment]::GetFolderPath('Desktop')) "$product.lnk")
)
# The option of the uninstaller that also deletes the data when nobody can answer.
$dataOption = '/DATA'
# The name that Windows gives to the key of the local database.
$keyName = "local database.$identifier"

function Wait-Until([string] $What, [scriptblock] $Try, [int] $Seconds = 60) {
    $end = [DateTime]::Now.AddSeconds($Seconds)
    while ([DateTime]::Now -lt $end) {
        $answer = & $Try
        if ($answer) { return $answer }
        Start-Sleep -Milliseconds 100
    }
    throw "Not seen in $Seconds seconds: $What"
}

function Assert([string] $What, [bool] $IsTrue) {
    if (-not $IsTrue) { throw "Wrong: $What" }
    Write-Output "ok: $What"
}

function Install-App {
    $done = Start-Process $Installer '/S' -PassThru -Wait
    Assert "the installer ends well (was $($done.ExitCode))" ($done.ExitCode -eq 0)
    Assert 'the program is in the folder of the person' (Test-Path $program)
}

# The uninstaller continues from a copy of itself, so its end is the moment when the program is gone.
function Uninstall-App([string[]] $Options) {
    Start-Process $remover (@('/S') + $Options) -Wait
    $null = Wait-Until 'the program is gone' { -not (Test-Path $program) -and -not (Test-Path $remover) }
    Assert 'the folder of the program is gone' (-not (Test-Path $folder))
    Assert 'Windows does not list the app any more' (-not (Test-Path $removeKey))
    foreach ($shortcut in $shortcuts) {
        Assert "no shortcut stays: $shortcut" (-not (Test-Path $shortcut))
    }
}

# Says whether Windows keeps the key of the local database for this person.
function Test-Key {
    return [bool] ((cmdkey /list) -match [regex]::Escape($keyName))
}

function Save-Image([string] $Name) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = [System.Drawing.Bitmap]::new($area.Width, $area.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($image)
    $graphics.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $image.Save((Join-Path $Output "$Name.png"))
    $graphics.Dispose()
    $image.Dispose()
}

$null = New-Item -ItemType Directory -Force $Output
$Installer = (Resolve-Path $Installer).Path
Assert 'no data before the installation' (-not (Test-Path $data))

Install-App
$listed = Get-ItemProperty $removeKey
Assert 'Windows lists the app with its name' ($listed.DisplayName -eq $product)
Write-Output "version: $($listed.DisplayVersion)"
foreach ($shortcut in $shortcuts) {
    Assert "a shortcut: $shortcut" (Test-Path $shortcut)
}
$icon = [System.Drawing.Icon]::ExtractAssociatedIcon($program)
$icon.ToBitmap().Save((Join-Path $Output 'icon.png'))
$description = [Diagnostics.FileVersionInfo]::GetVersionInfo($program).FileDescription
Assert "the file has the name of the app (was '$description')" ($description -eq $product)

# The app as a person opens it: no options, so the data goes to the usual folder.
$log = Join-Path $Output 'app'
$app = Start-Process $program -PassThru -RedirectStandardOutput "$log.out.txt" -RedirectStandardError "$log.err.txt"
# Without this, the exit code is lost when the process ends.
$null = $app.Handle
$null = Wait-Until 'the window' {
    if ($app.HasExited) { throw "The program ended: $(Get-Content "$log.err.txt" -Raw)" }
    $app.Refresh()
    $app.MainWindowHandle -ne 0
}
Start-Sleep -Seconds 3
Save-Image 'installed'
Assert 'the data is in the folder of the person' (Test-Path $data)
Assert 'the key of the local database is in Windows' (Test-Key)
$null = $app.CloseMainWindow()
Assert 'the program ends' $app.WaitForExit(20000)
Assert "exit code 0 (was $($app.ExitCode))" ($app.ExitCode -eq 0)

# A second installation replaces the first one, as an update does.
Install-App

Uninstall-App @()
Assert 'the data stays when nobody says to delete it' (Test-Path $data)
Assert 'the key stays with the data' (Test-Key)

Install-App
Uninstall-App @($dataOption)
Assert 'the data is gone when the command says so' (-not (Test-Path $data))
# The uninstaller deletes the key last, and it can still run when its files are gone.
$null = Wait-Until 'the key is gone with the data' { -not (Test-Key) } 10
Write-Output 'ok: the key is gone with the data'
