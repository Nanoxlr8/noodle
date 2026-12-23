# Installs Noodle like a user does and checks what only an installed Noodle shows: it starts with Windows, comes back when
# it was ended or hangs, stays away after it was closed on purpose, and leaves nothing behind.
# It changes the user's own Noodle, so run it on a test machine only: pwsh src-tauri/tests/installed.ps1 <setup.exe>
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:LOCALAPPDATA 'Noodle'
$exe = Join-Path $folder 'noodle.exe'
$data = Join-Path $env:APPDATA 'noodle'
$api = 'http://127.0.0.1:47321'
$task = 'Noodle keep-alive'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Win -Name Process -MemberDefinition '[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);'

function Wait-For([string]$what, [int]$seconds, [scriptblock]$check) {
  $watch = [Diagnostics.Stopwatch]::StartNew()
  while (!(& $check)) {
    if ($watch.Elapsed.TotalSeconds -gt $seconds) { throw "$what`: not within $seconds s" }
    Start-Sleep -Milliseconds 200
  }
  Write-Host "$what`: $([int]$watch.Elapsed.TotalMilliseconds) ms"
}

# `Start-Process -Wait` also waits for the Noodle that the installer starts, which is for ever. Returns the exit code.
function Invoke-Program([string]$file, [string]$argument) {
  $process = Start-Process $file -ArgumentList $argument -PassThru
  $null = $process.Handle # Without this the exit code is lost.
  if (!$process.WaitForExit(120000)) { throw "$file $argument`: still running after 120 s" }
  $process.ExitCode
}

function Get-Noodle { Get-Process noodle -ErrorAction Ignore }

function Test-Answer {
  try { (Invoke-RestMethod "$api/status" -TimeoutSec 2).open -is [bool] } catch { $false }
}

function Invoke-Check {
  Start-ScheduledTask $task
  Start-Sleep 1
  Wait-For 'the check is done' 60 { (Get-ScheduledTask $task).State -eq 'Ready' }
}

function Assert([bool]$holds, [string]$what) {
  if (!$holds) { throw "Not true: $what" }
  Write-Host "ok: $what"
}

# Presses a button of one of Noodle's pages by its name, like a screen reader does.
function Invoke-Button([string]$name) {
  $element = [System.Windows.Automation.AutomationElement]
  $is = { param($property, $value) New-Object System.Windows.Automation.PropertyCondition $property, $value }
  $button = New-Object System.Windows.Automation.AndCondition @(
    (& $is $element::NameProperty $name),
    (& $is $element::ControlTypeProperty ([System.Windows.Automation.ControlType]::Button)))
  $script:found = $null
  Wait-For "the button $name" 20 {
    foreach ($window in $element::RootElement.FindAll('Children', (& $is $element::NameProperty 'Noodle'))) {
      $script:found = $window.FindFirst('Descendants', $button)
      if ($script:found) { return $true }
    }
  }
  $script:found.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
}

# Prints the screen as numbered base64 lines, because the log is easier to reach than an artifact.
function Send-Shot([string]$name) {
  $area = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
  [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
  $stream = New-Object System.IO.MemoryStream
  $picture.Save($stream, [System.Drawing.Imaging.ImageFormat]::Jpeg)
  $text = [Convert]::ToBase64String($stream.ToArray())
  $parts = [Math]::Ceiling($text.Length / 8000)
  for ($i = 0; $i -lt $parts; $i++) {
    "@@IMG $name.jpg $i $parts " + $text.Substring($i * 8000, [Math]::Min(8000, $text.Length - $i * 8000))
  }
}

try {
  Assert ((Invoke-Program $Setup '/S') -eq 0) 'the installer succeeds'
  foreach ($file in 'noodle.exe', 'uninstall.exe', 'hooks\noodle_hook.js') {
    Assert (Test-Path (Join-Path $folder $file)) "$file is installed"
  }

  # The first start.
  Start-Process $exe
  Wait-For 'the first start answers' 60 { Test-Answer }
  Wait-For 'the task is registered' 20 { Get-ScheduledTask $task -ErrorAction Ignore }
  Assert ((Get-ItemProperty $run).Noodle -eq "`"$exe`" --quiet sign-in") 'Noodle starts with Windows'
  Start-Sleep 8
  Send-Shot 'settings'
  Invoke-RestMethod "$api/show" -Method Post | Out-Null
  Start-Sleep 5
  Send-Shot 'nudge'
  Invoke-Button 'Start'
  Wait-For 'the exercise runs' 10 { (Invoke-RestMethod "$api/status").state -eq 'running' }
  Start-Sleep 3
  Send-Shot 'exercise'

  # A healthy Noodle is left alone.
  $first = (Get-Noodle).Id
  Invoke-Check
  Assert ((Get-Noodle).Id -eq $first) 'the check leaves a healthy Noodle alone'

  # Ended from outside.
  Stop-Process -Id $first -Force
  Wait-For 'it is gone' 10 { !(Get-Noodle) }
  Invoke-Check
  Wait-For 'it is back after being ended' 30 { Test-Answer }

  # Hanging.
  $second = Get-Noodle
  [Win.Process]::NtSuspendProcess($second.Handle) | Out-Null
  Invoke-Check
  Wait-For 'it is back after hanging' 30 { Test-Answer }
  Assert ((Get-Noodle).Id -ne $second.Id) 'the hanging Noodle was replaced'

  # An update closes Noodle, replaces it and starts it again.
  $third = (Get-Noodle).Id
  Assert ((Invoke-Program $Setup '/S') -eq 0) 'the installer succeeds'
  Wait-For 'it is back after an update' 30 { Test-Answer }
  Assert ((Get-Noodle).Id -ne $third) 'the update started the new program'

  # Closed on purpose.
  Assert ((Invoke-Program $exe '--close') -eq 1) 'it closes when asked'
  Invoke-Check
  Start-Sleep 5
  Assert (!(Get-Noodle)) 'it stays away after it was closed on purpose'

  # Uninstalled while it runs.
  Start-Process $exe -ArgumentList '--quiet', 'sign-in'
  Wait-For 'it runs again' 30 { Test-Answer }
  # The uninstaller goes on in a copy of itself.
  $null = Invoke-Program (Join-Path $folder 'uninstall.exe') '/S'
  Wait-For 'the folder is removed' 60 { !(Test-Path $folder) }
  Assert (!(Get-Noodle)) 'nothing runs after uninstalling'
  Assert (!(Get-ScheduledTask $task -ErrorAction Ignore)) 'the task is removed'
  Assert ($null -eq (Get-ItemProperty $run).Noodle) 'the start entry is removed'
  Assert (Test-Path (Join-Path $data 'settings.json')) 'the settings are kept'
} finally {
  Write-Host '--- noodle.log'
  Get-Content (Join-Path $data 'noodle.log') -ErrorAction Ignore
}
