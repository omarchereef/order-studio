# Use both versions the same way, with the data of a busy studio, and follow their memory.
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force out | Out-Null
function Run($file, $arguments) { $p = Start-Process $file $arguments -PassThru; $p.WaitForExit() }
$dir = "$env:LOCALAPPDATA\Programs\Order Studio"; $exe = "$dir\OrderStudio.exe"; $roam = "$env:APPDATA\Order Studio"
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "resolution: $_" }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type 'using System; using System.Runtime.InteropServices; public class W { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e); }'
[W]::SetProcessDPIAware() | Out-Null
$S = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
"screen $($S.Width)x$($S.Height), $env:NUMBER_OF_PROCESSORS processors" | Tee-Object -Append out/results.txt
function Shot($name) { $i = New-Object System.Drawing.Bitmap $S.Width, $S.Height; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($S.Location, [System.Drawing.Point]::Empty, $S.Size); $i.Save("$PWD\out\$name.png"); $g.Dispose(); $i.Dispose() }
function Procs { @(Get-Process OrderStudio -ErrorAction SilentlyContinue) }
function Stop-App { Procs | Stop-Process -Force; Start-Sleep 2 }
function Wait-Window { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt 60) { $p = Procs | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1; if ($p) { return $p }; Start-Sleep -Milliseconds 20 }; throw 'no window' }
function Say($what) {
  $p = Procs; $ids = $p.Id
  $priv = (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object WorkingSetPrivate -Sum).Sum
  $cpu = ($p | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
  "{0,-28} task manager {1,6:N0} MB   working set {2,6:N0} MB   commit {3,6:N0} MB   processor {4,6:N1} s" -f $what, ($priv / 1MB), (($p | Measure-Object WorkingSet64 -Sum).Sum / 1MB), (($p | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB), $cpu | Tee-Object -Append out/results.txt }
function Click($x, $y) { [W]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 60; [W]::mouse_event(2, 0, 0, 0, 0); [W]::mouse_event(4, 0, 0, 0, 0) }
function Wheel($n, $d) { foreach ($i in 1..$n) { [W]::mouse_event(0x800, 0, 0, $d, 0); Start-Sleep -Milliseconds 40 } }
function Sweep { foreach ($i in 0..60) { [W]::SetCursorPos([int]($S.Width * (0.25 + 0.011 * $i)), [int]($S.Height * (0.35 + 0.006 * $i))) | Out-Null; Start-Sleep -Milliseconds 16 } }
function Use-App($name) {
  Stop-App; Start-Process $exe; $null = Wait-Window; Start-Sleep 6; $w = Wait-Window
  Get-Process WindowsTerminal, conhost, cmd -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { [W]::ShowWindow($_.MainWindowHandle, 6) | Out-Null }
  "window: $($w.MainWindowTitle)" | Tee-Object -Append out/results.txt
  [W]::ShowWindow($w.MainWindowHandle, 3) | Out-Null; [W]::SetForegroundWindow($w.MainWindowHandle) | Out-Null; Start-Sleep 2; Click ([int]($S.Width * 0.5)) 18; Start-Sleep 2; Shot "$name-start"
  Say "$name start"
  $pages = [ordered]@{ dashboard = 146; notes = 194; projects = 242; boards = 290; tasks = 338; clients = 386; map = 434; finance = 482; invoices = 530 }
  foreach ($round in 1..3) {
    foreach ($p in $pages.Keys) {
      Click 100 $pages[$p]; Start-Sleep -Milliseconds 1500
      [W]::SetCursorPos([int]($S.Width * 0.6), [int]($S.Height * 0.6)) | Out-Null
      Wheel 15 -120; Sweep; Wheel 15 120; Start-Sleep -Milliseconds 500
      if ($round -eq 1) { Shot "$name-$p" }
      if ($round -eq 1 -or $p -eq 'map') { Say "$name $round $p" }
    }
  }
  Start-Sleep 15; Say "$name after a rest"
  Click 100 434; Start-Sleep 3
  foreach ($what in 'mapsweep', 'maprest', 'scroll', 'pages') {
    if ($what -eq 'scroll') { Click 100 386; Start-Sleep 2; [W]::SetCursorPos([int]($S.Width * 0.6), [int]($S.Height * 0.6)) | Out-Null }
    $f = Start-Process python ".github/flicker.py $name-$what 6" -NoNewWindow -PassThru -RedirectStandardOutput "out/f.txt"
    Start-Sleep 2
    if ($what -eq 'mapsweep') { foreach ($y in 0.40, 0.62, 0.8) { foreach ($i in 0..45) { [W]::SetCursorPos([int]($S.Width * (0.2 + 0.015 * $i)), [int]($S.Height * $y)) | Out-Null; Start-Sleep -Milliseconds 25 } } } elseif ($what -eq 'scroll') { Wheel 20 -120; Wheel 20 120 } elseif ($what -eq 'pages') { foreach ($y in 482, 242, 146) { Click 100 $y; Start-Sleep -Milliseconds 1100 } }
    $f.WaitForExit(); Get-Content out/f.txt | Tee-Object -Append out/results.txt
  } }
"" | Out-Null
Run (Get-ChildItem dist/portable -Recurse -Filter OrderStudio.exe).FullName seed-demo
python .github/bigdata.py "$roam\data"
Run dist/old.exe /S; $null = Wait-Window; Start-Sleep 5
Use-App old
Stop-App
Run dist/new.exe /S; $null = Wait-Window; Start-Sleep 5
Use-App new
Stop-App
