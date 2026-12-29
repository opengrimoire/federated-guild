# Opens the real window on Windows, reads it as a screen reader does, saves an image and measures it.
# The program needs the feature `scenes`.
param(
    [Parameter(Mandatory)] [string] $Program,
    [Parameter(Mandatory)] [string] $Output
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
$scope = [System.Windows.Automation.TreeScope]::Descendants
$nameOf = [System.Windows.Automation.AutomationElement]::NameProperty
$WindowSubsystem = 2

function Wait-Until([string] $What, [scriptblock] $Try, [int] $Seconds = 30) {
    $end = [DateTime]::Now.AddSeconds($Seconds)
    while ([DateTime]::Now -lt $end) {
        $answer = & $Try
        if ($answer) { return $answer }
        Start-Sleep -Milliseconds 50
    }
    throw "Not seen in $Seconds seconds: $What"
}

function Assert([string] $What, [bool] $IsTrue) {
    if (-not $IsTrue) { throw "Wrong: $What" }
    Write-Output "ok: $What"
}

function Open-Program([string[]] $Arguments, [string] $Log) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process $Program $Arguments -PassThru -RedirectStandardOutput "$Log.out.txt" -RedirectStandardError "$Log.err.txt"
    # Without this, the exit code is lost when the process ends.
    $null = $process.Handle
    $null = Wait-Until 'the window' {
        if ($process.HasExited) { throw "The program ended: $(Get-Content "$Log.err.txt" -Raw)" }
        $process.Refresh()
        $process.MainWindowHandle -ne 0
    }
    Write-Host "window after $($watch.ElapsedMilliseconds) ms"
    return $process
}

function Close-Program($Process) {
    $null = $Process.CloseMainWindow()
    Assert 'the program ends' $Process.WaitForExit(20000)
    Assert "exit code 0 (was $($Process.ExitCode))" ($Process.ExitCode -eq 0)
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

function Measure-Idle($Process, [int] $Seconds = 10) {
    Start-Sleep -Seconds 3
    $Process.Refresh()
    $before = $Process.TotalProcessorTime
    Start-Sleep -Seconds $Seconds
    $Process.Refresh()
    $used = ($Process.TotalProcessorTime - $before).TotalSeconds / $Seconds
    Write-Output ('idle: {0:P1} of one core, {1:N0} MB in use, {2:N0} MB private' -f $used, ($Process.WorkingSet64 / 1MB), ($Process.PrivateMemorySize64 / 1MB))
}

function Find-Part($Window, [string] $Name) {
    $wanted = [System.Windows.Automation.PropertyCondition]::new($nameOf, $Name)
    return Wait-Until "the part '$Name'" { $Window.FindFirst($scope, $wanted) }
}

$null = New-Item -ItemType Directory -Force $Output
$Program = (Resolve-Path $Program).Path

# The file itself: a program with a window, and nothing to install first.
$bytes = [IO.File]::ReadAllBytes($Program)
$header = [BitConverter]::ToInt32($bytes, 0x3c)
Assert 'no console opens' ([BitConverter]::ToUInt16($bytes, $header + 0x5c) -eq $WindowSubsystem)
$text = [Text.Encoding]::Latin1.GetString($bytes)
foreach ($library in 'VCRUNTIME140', 'MSVCP140') {
    Assert "$library is not needed" (-not ($text -match "(?i)$library(_1)?\.dll"))
}
Write-Output ('size: {0:N1} MB' -f ($bytes.Length / 1MB))
Get-CimInstance Win32_VideoController | ForEach-Object { Write-Output "graphics: $($_.Name)" }

# The app, with an empty data folder.
$data = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
$app = Open-Program @('--data', $data, '--key-in-file') (Join-Path $Output 'app')
Measure-Idle $app
Save-Image 'app'
Close-Program $app

# The page with all controls.
$page = Open-Program @('--scene', 'controls') (Join-Path $Output 'controls')
Measure-Idle $page
Save-Image 'controls'
$window = [System.Windows.Automation.AutomationElement]::FromHandle($page.MainWindowHandle)
$question = Find-Part $window 'Question'
$window.FindAll($scope, [System.Windows.Automation.Condition]::TrueCondition) | Select-Object -First 40 | ForEach-Object {
    Write-Output "part: $($_.Current.ControlType.ProgrammaticName) '$($_.Current.Name)'"
}
$value = $question.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
$value.SetValue('¿Cuántos niños?')
$null = Wait-Until 'the new value' { $value.Current.Value -eq '¿Cuántos niños?' }
Write-Output 'ok: a value from outside'
$letters = $question.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern)
Assert 'the text by letters' ($letters.DocumentRange.GetText(-1) -eq '¿Cuántos niños?')
$word = $letters.DocumentRange.Clone()
$word.ExpandToEnclosingUnit([System.Windows.Automation.Text.TextUnit]::Word)
Write-Output "first word: '$($word.GetText(-1))'"
Assert 'the place of the letters' ($letters.DocumentRange.GetBoundingRectangles().Count -gt 0)
$cell = Find-Part $window 'January 2025'
Assert 'the table' ($null -ne (Find-Part $window 'Nights by month') -and $null -ne $cell)
$null = Find-Part $window 'Nothing'
(Find-Part $window 'Approve').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
$null = Find-Part $window 'main'
Write-Output 'ok: a button works from outside'
Save-Image 'controls-after'

# The keyboard needs the focus of the system, so it comes last.
$question.SetFocus()
[System.Windows.Forms.SendKeys]::SendWait("{END}{!}")
$null = Wait-Until 'the key' { $value.Current.Value -eq '¿Cuántos niños?!' }
Write-Output 'ok: the keyboard writes'
Close-Program $page
