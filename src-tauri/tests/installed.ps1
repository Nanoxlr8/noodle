# Installs Noodle like a user does and checks on the real desktop what only an installed Noodle shows: the card in its corner,
# the keyboard left alone, clicks, memory, starting with Windows, coming back after it was ended or hangs, staying away after
# Quit, and a clean uninstall. The screenshots are printed into the log.
# It changes the user's own Noodle, so run it on a test machine only: pwsh src-tauri/tests/installed.ps1 <setup.exe>
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'

$folder = Join-Path $env:LOCALAPPDATA 'Noodle'
$exe = Join-Path $folder 'noodle.exe'
$data = Join-Path $env:APPDATA 'noodle'
$browserFiles = Join-Path $env:LOCALAPPDATA 'dev.noodle.companion'
$api = 'http://127.0.0.1:47321'
$task = 'Noodle keep-alive'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Desktop {
  [StructLayout(LayoutKind.Sequential)] struct Mouse { public int X, Y; public uint Data, Flags, Time; public IntPtr Extra; }
  [StructLayout(LayoutKind.Sequential)] struct Key { public ushort Code, Scan; public uint Flags, Time; public IntPtr Extra; }
  [StructLayout(LayoutKind.Explicit)] struct Either { [FieldOffset(0)] public Mouse Mouse; [FieldOffset(0)] public Key Key; }
  [StructLayout(LayoutKind.Sequential)] struct Input { public uint Type; public Either Is; }
  [DllImport("user32.dll")] static extern uint SendInput(uint count, Input[] inputs, int size);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string name, string title);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr length, System.Text.StringBuilder text);
  [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr wparam, IntPtr lparam);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr menu, uint item, System.Text.StringBuilder text, int length, uint flags);
  [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr window, IntPtr menu, uint item, out System.Drawing.Rectangle edges);
  [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);

  static void Send(params Input[] inputs) {
    if (SendInput((uint)inputs.Length, inputs, Marshal.SizeOf<Input>()) != inputs.Length) throw new Exception("SendInput was refused");
  }
  public static void Click(double x, double y) {
    SetCursorPos((int)x, (int)y);
    System.Threading.Thread.Sleep(150);
    Input down = new Input(), up = new Input();
    down.Is.Mouse.Flags = 2; up.Is.Mouse.Flags = 4;
    Send(down, up);
  }
  public static void Type(string text) {
    foreach (char letter in text) {
      Input down = new Input { Type = 1 }, up = new Input { Type = 1 };
      down.Is.Key.Scan = up.Is.Key.Scan = letter;
      down.Is.Key.Flags = 4; up.Is.Key.Flags = 6;
      Send(down, up);
      System.Threading.Thread.Sleep(20);
    }
  }
  // Clicks an entry of the menu that is open.
  public static void Choose(string entry) {
    IntPtr menu = SendMessage(FindWindowEx(IntPtr.Zero, IntPtr.Zero, "#32768", null), 0x01E1, IntPtr.Zero, IntPtr.Zero);
    for (uint i = 0; i < GetMenuItemCount(menu); i++) {
      var text = new System.Text.StringBuilder(100);
      GetMenuString(menu, i, text, text.Capacity, 0x400);
      System.Drawing.Rectangle edges; // Windows writes right and bottom where this has width and height.
      if (text.ToString() == entry && GetMenuItemRect(IntPtr.Zero, menu, i, out edges)) {
        Click((edges.X + edges.Width) / 2, (edges.Y + edges.Height) / 2);
        return;
      }
    }
    throw new Exception("the menu has no entry " + entry);
  }
  // What is written in a Notepad window.
  public static string Read(IntPtr notepad) {
    var text = new System.Text.StringBuilder(500);
    SendMessage(FindWindowEx(notepad, IntPtr.Zero, "Edit", null), 0x000D, (IntPtr)text.Capacity, text);
    return text.ToString();
  }
  public static int Foreground() { uint process; GetWindowThreadProcessId(GetForegroundWindow(), out process); return (int)process; }
}
'@ -ReferencedAssemblies System.Drawing.Primitives, System.Threading.Thread, System.Runtime, System.Runtime.InteropServices

function Wait-For([string]$what, [int]$seconds, [scriptblock]$check) {
  $watch = [Diagnostics.Stopwatch]::StartNew()
  while (!(& $check)) {
    if ($watch.Elapsed.TotalSeconds -gt $seconds) { Send-Shot 'failure'; throw "$what`: not within $seconds s" }
    Start-Sleep -Milliseconds 100
  }
  Write-Host "$what`: $([int]$watch.Elapsed.TotalMilliseconds) ms"
}

function Assert([bool]$holds, [string]$what) {
  if (!$holds) { Send-Shot 'failure'; throw "Not true: $what" }
  Write-Host "ok: $what"
}

# ---- Noodle ----

# `Start-Process -Wait` also waits for the Noodle that the installer starts, which is for ever. Returns the exit code.
function Invoke-Program([string]$file, [string]$argument) {
  $process = Start-Process $file -ArgumentList $argument -PassThru
  $null = $process.Handle # Without this the exit code is lost.
  if (!$process.WaitForExit(120000)) { throw "$file $argument`: still running after 120 s" }
  $process.ExitCode
}

function Get-Noodle { Get-Process noodle -ErrorAction Ignore }
function Get-Browser { @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object CommandLine -like '*dev.noodle.companion*') }
function Get-State { (Invoke-RestMethod "$api/status").state }
function Show-Card { Invoke-RestMethod "$api/show" -Method Post | Out-Null }

function Test-Answer {
  try { (Invoke-RestMethod "$api/status" -TimeoutSec 2).open -is [bool] } catch { $false }
}

# Lets the keep-alive task look now instead of at its next turn.
function Invoke-Check {
  Start-ScheduledTask $task
  Start-Sleep 1
  Wait-For 'the check is done' 60 { (Get-ScheduledTask $task).State -eq 'Ready' }
}

function Measure-Idle([string]$when) {
  Start-Sleep 8
  $before = Get-Noodle
  $spent = $before.TotalProcessorTime
  Start-Sleep 30
  $now = Get-Noodle
  $cpu = ($now.TotalProcessorTime - $spent).TotalMilliseconds
  $private = [Math]::Round($now.PrivateMemorySize64 / 1MB, 1)
  Write-Host "idle ${when}: $private MB private, $([Math]::Round($now.WorkingSet64 / 1MB, 1)) MB working set, $($now.Threads.Count) threads, $cpu ms of CPU in 30 s"
  Assert ($private -lt 12) 'idle memory is a few MB'
  Assert ($cpu -lt 100) 'idle CPU is next to nothing'
}

# ---- What is on the screen ----

$element = [System.Windows.Automation.AutomationElement]
$kinds = [System.Windows.Automation.ControlType]

function New-Condition($property, $value) { New-Object System.Windows.Automation.PropertyCondition $property, $value }

# The card and Settings. Noodle's other windows are helpers without a title.
function Get-Windows {
  $element::RootElement.FindAll('Children', (New-Condition $element::ProcessIdProperty (Get-Noodle).Id)) |
    Where-Object { $_.Current.Name -eq 'Noodle' -and $_.Current.BoundingRectangle.Width -gt 0 }
}

# Presses a button with the real mouse, wherever its name says it is.
function Invoke-Click([string]$name, [scriptblock]$where = { Get-Windows }) {
  $script:found = $null
  Wait-For "`"$name`" is there" 20 {
    $script:found = & $where | ForEach-Object { $_.FindAll('Descendants', (New-Condition $element::NameProperty $name)) } |
      Where-Object { $_.Current.ControlType -eq $kinds::Button -and $_.Current.BoundingRectangle.Width -gt 0 -and !$_.Current.IsOffscreen } |
      Select-Object -First 1
    $null -ne $script:found
  }
  $box = $script:found.Current.BoundingRectangle
  [Desktop]::Click($box.X + $box.Width / 2, $box.Y + $box.Height / 2)
}

function Get-Picture($area) {
  $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
  $canvas = [System.Drawing.Graphics]::FromImage($picture)
  $canvas.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
  $canvas.Dispose()
  $picture
}

# Prints a picture as numbered base64 lines, because the log is easier to reach than an artifact.
function Send-Picture([string]$name, $picture) {
  $stream = New-Object System.IO.MemoryStream
  $picture.Save($stream, [System.Drawing.Imaging.ImageFormat]::Jpeg)
  $text = [Convert]::ToBase64String($stream.ToArray())
  $parts = [Math]::Ceiling($text.Length / 8000)
  for ($i = 0; $i -lt $parts; $i++) {
    Write-Host ("@@IMG $name.jpg $i $parts " + $text.Substring($i * 8000, [Math]::Min(8000, $text.Length - $i * 8000)))
  }
}

function Send-Shot([string]$name) { Send-Picture $name (Get-Picture ([System.Windows.Forms.SystemInformation]::VirtualScreen)) }

$screen = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
$cardArea = New-Object System.Drawing.Rectangle ($screen.Right - 440), ($screen.Bottom - 248), 440, 248

# The corner of the screen many times in a row, on one sheet: shows flashes and jumps.
function Send-Film([string]$name, [int]$count, [int]$pause) {
  $frames = for ($i = 0; $i -lt $count; $i++) { Get-Picture $cardArea; Start-Sleep -Milliseconds $pause }
  $sheet = New-Object System.Drawing.Bitmap 1320, (248 * [Math]::Ceiling($count / 3))
  $canvas = [System.Drawing.Graphics]::FromImage($sheet)
  for ($i = 0; $i -lt $count; $i++) { $canvas.DrawImage($frames[$i], 440 * ($i % 3), 248 * [Math]::Floor($i / 3), 440, 248) }
  Send-Picture $name $sheet
}

# ---- The story ----

try {
  Assert ((Invoke-Program $Setup '/S') -eq 0) 'the installer succeeds'
  foreach ($file in 'noodle.exe', 'uninstall.exe', 'hooks\noodle_hook.js') {
    Assert (Test-Path (Join-Path $folder $file)) "$file is installed"
  }
  Assert ((Get-ItemProperty $run).Noodle -eq "`"$exe`" --quiet sign-in") 'Noodle starts with Windows'
  $next = (Get-ScheduledTaskInfo $task).NextRunTime
  Assert ($next -lt (Get-Date).AddMinutes(6)) "Windows looks after it every five minutes, next at $next"

  # The first start says hello.
  Start-Process $exe
  Wait-For 'the first start answers' 60 { Test-Answer }
  Wait-For 'Settings opens' 60 { Get-Windows }
  Start-Sleep 5
  Send-Shot 'first-start'
  @(Get-Windows)[0].GetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern).Close()
  Wait-For 'WebView2 is gone after Settings' 20 { !(Get-Browser) }

  # A card appears while someone types in Notepad.
  Start-Process notepad
  Wait-For 'Notepad is open' 30 { Get-Process notepad -ErrorAction Ignore | Where-Object MainWindowHandle -ne 0 }
  Start-Sleep 3
  $notepad = Get-Process notepad | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1
  $box = $element::FromHandle($notepad.MainWindowHandle).Current.BoundingRectangle
  [Desktop]::Click($box.X + 200, $box.Y + 150)
  [Desktop]::Type('before ')
  Show-Card
  Wait-For 'the card is there' 30 { Get-Windows }
  [Desktop]::Type('during ')
  Start-Sleep 2
  Send-Shot 'reminder'
  $box = @(Get-Windows)[0].Current.BoundingRectangle
  $right = $screen.Right - $box.Right; $bottom = $screen.Bottom - $box.Bottom
  Assert ($right -in 0..34 -and $bottom -in 0..34) "the card is in the bottom right corner ($right and $bottom px from the edges)"
  Invoke-Click 'Start'
  Send-Film 'growing' 9 20
  Wait-For 'a real click starts the exercise' 5 { (Get-State) -eq 'running' }
  [Desktop]::Type('after')
  Start-Sleep 4
  Send-Shot 'exercise'
  Invoke-Click 'How to do it'
  Start-Sleep 1
  Send-Picture 'how-to' (Get-Picture $cardArea)
  Invoke-Click 'How to do it'
  Invoke-Click 'Pause'
  Wait-For 'it pauses' 5 { (Get-State) -eq 'paused' }
  Start-Sleep 1
  Send-Picture 'paused' (Get-Picture $cardArea)
  Invoke-Click 'Resume'
  Wait-For 'it goes on' 5 { (Get-State) -eq 'running' }
  Assert ([Desktop]::Foreground() -eq $notepad.Id) 'Notepad has kept the focus through all clicks'
  $typed = [Desktop]::Read($notepad.MainWindowHandle)
  Assert ($typed -eq 'before during after') "no letter was lost: `"$($typed)`""
  Write-Host "with a card open: $(((Get-Browser | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction Ignore } | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB).ToString('0')) MB private in WebView2"
  Start-Sleep 1
  Invoke-Click 'Close'
  Wait-For 'the card is gone' 5 { !(Get-Windows) }
  Wait-For 'WebView2 is gone after the card' 20 { !(Get-Browser) }
  $notepad | Stop-Process -Force
  Measure-Idle 'after a break'

  # The tray. A menu that stays open does not count as a hang.
  $first = (Get-Noodle).Id
  $tray = { $element::RootElement.FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.ClassName -in 'Shell_TrayWnd', 'TopLevelWindowForOverflowXamlIsland' } }
  function Open-Tray {
    Invoke-Click 'Show Hidden Icons' $tray
    Start-Sleep 2
    $icon = & $tray | ForEach-Object { $_.FindAll('Descendants', (New-Condition $element::ControlTypeProperty $kinds::Button)) } |
      Where-Object { $_.Current.Name -like 'Noodle*Next break*' } | Select-Object -First 1
    Assert ($null -ne $icon) 'the tray icon says when the next break is'
    $box = $icon.Current.BoundingRectangle
    [Desktop]::Click($box.X + $box.Width / 2, $box.Y + $box.Height / 2)
    Start-Sleep 1
  }
  Open-Tray
  Send-Shot 'tray'
  Invoke-Check
  Assert ((Get-Noodle).Id -eq $first) 'the check leaves a healthy Noodle alone, even with its menu open'
  [Desktop]::Choose('Settings' + [char]0x2026)
  Wait-For 'Settings opens from the tray' 20 { Get-Windows }

  # Only one at a time.
  Start-Process $exe
  Start-Sleep 3
  Assert (@(Get-Noodle).Count -eq 1 -and (Get-Noodle).Id -eq $first -and @(Get-Windows).Count -eq 1) 'a second start shows the Noodle that runs'

  # Ended from outside, it comes back without help.
  Stop-Process -Id $first -Force
  Wait-For 'it is gone' 10 { !(Get-Noodle) }
  Wait-For 'it is back by itself after being ended' 330 { Test-Answer }

  # Hanging.
  $second = Get-Noodle
  [Desktop]::NtSuspendProcess($second.Handle) | Out-Null
  Invoke-Check
  Wait-For 'it is back after hanging' 30 { Test-Answer }
  Assert ((Get-Noodle).Id -ne $second.Id) 'the hanging Noodle was replaced'

  # An update closes Noodle, replaces it and starts it again.
  $third = (Get-Noodle).Id
  Assert ((Invoke-Program $Setup '/S') -eq 0) 'the update succeeds'
  Wait-For 'it is back after an update' 30 { Test-Answer }
  Assert ((Get-Noodle).Id -ne $third) 'the update started the new program'

  # Quit means quit.
  Open-Tray
  [Desktop]::Choose('Quit Noodle')
  Wait-For 'it quits' 10 { !(Get-Noodle) }
  Invoke-Check
  Start-Sleep 5
  Assert (!(Get-Noodle)) 'it stays away after Quit'

  # The other language and theme, from a file edited by hand.
  $file = Join-Path $data 'settings.json'
  $settings = Get-Content $file -Raw | ConvertFrom-Json
  $settings.language = 'ar'; $settings.theme = 'dark'; $settings.mascot = 'sammy'
  $settings | ConvertTo-Json -Depth 5 | Set-Content $file -Encoding utf8BOM
  Start-Process $exe
  Wait-For 'it starts again by hand' 30 { Test-Answer }
  Measure-Idle 'before the first window'
  Show-Card
  Wait-For 'the Arabic card is there' 30 { Get-Windows }
  Start-Sleep 2
  Send-Picture 'reminder-arabic' (Get-Picture $cardArea)
  Invoke-Click 'ابدأ'
  Wait-For 'the exercise runs' 5 { (Get-State) -eq 'running' }
  Start-Sleep 7
  Start-Process $exe
  Start-Sleep 5
  Send-Shot 'arabic'

  # Uninstalled while it runs, with windows open. The uninstaller goes on in a copy of itself.
  $null = Invoke-Program (Join-Path $folder 'uninstall.exe') '/S'
  Wait-For 'the folder is removed' 60 { !(Test-Path $folder) }
  Wait-For 'the files of WebView2 are removed' 20 { !(Test-Path $browserFiles) }
  Assert (!(Get-Noodle) -and !(Get-Browser)) 'nothing runs after uninstalling'
  Assert (!(Get-ScheduledTask $task -ErrorAction Ignore)) 'the task is removed'
  Assert ($null -eq (Get-ItemProperty $run).Noodle) 'the start entry is removed'
  foreach ($link in 'Desktop', 'Programs') {
    Assert (!(Get-ChildItem ([Environment]::GetFolderPath($link)) -Recurse -Filter 'Noodle*.lnk')) "no shortcut is left in $link"
  }
  Assert (Test-Path $file) 'the settings are kept'

  # Installed again, it finds the settings and starts with Windows as before.
  Assert ((Invoke-Program $Setup '/S') -eq 0) 'the installer succeeds again'
  Assert ($null -ne (Get-ItemProperty $run).Noodle -and !!(Get-ScheduledTask $task -ErrorAction Ignore)) 'it starts with Windows again'
  $null = Invoke-Program (Join-Path $folder 'uninstall.exe') '/S'
  Wait-For 'the folder is removed' 60 { !(Test-Path $folder) }
} finally {
  Write-Host '--- noodle.log'
  Get-Content (Join-Path $data 'noodle.log') -ErrorAction Ignore
}
