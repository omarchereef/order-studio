$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force out | Out-Null
# (Start-Process -Wait would also wait for the app that the installer starts)
function Run($file, $arguments) { $p = Start-Process $file $arguments -PassThru; $p.WaitForExit() }
$dir = "$env:LOCALAPPDATA\Programs\Order Studio"; $exe = "$dir\OrderStudio.exe"; $roam = "$env:APPDATA\Order Studio"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type 'using System; using System.Runtime.InteropServices; public class W { [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e); }'
[W]::SetProcessDPIAware() | Out-Null
function Shot($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $i.Save("$PWD\out\$name.png"); $g.Dispose() }
function Procs { @(Get-Process OrderStudio -ErrorAction SilentlyContinue) }
function Stop-App { Procs | Stop-Process -Force; Start-Sleep 2 }
function Wait-Window { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.Elapsed.TotalSeconds -lt 60) { $p = Procs | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1; if ($p) { return $p }; Start-Sleep -Milliseconds 20 }; throw 'no window' }
function Measure-App($name) {
  $starts = foreach ($i in 1..4) { Stop-App; $t = [Diagnostics.Stopwatch]::StartNew(); Start-Process $exe; $null = Wait-Window; $t.ElapsedMilliseconds }
  Start-Sleep 20
  $cpu1 = (Procs | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
  Start-Sleep 20
  $p = Procs; $cpu2 = ($p | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
  $ids = $p.Id
  $priv = (Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess } | Measure-Object WorkingSetPrivate -Sum).Sum
  Shot $name
  [pscustomobject]@{ name = $name; processes = $p.Count
    private_working_set_MB = [math]::Round($priv / 1MB, 1)
    working_set_MB = [math]::Round((($p | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 1)
    commit_MB = [math]::Round((($p | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB, 1)
    idle_cpu_ms_in_20s = [math]::Round($cpu2 - $cpu1); window_ms = ($starts -join ' ')
    folder_MB = [math]::Round(((Get-ChildItem $dir -Recurse -File | Measure-Object Length -Sum).Sum) / 1MB, 1) } | Tee-Object -Append out/results.txt | Out-Host }
"installers: old $((Get-Item dist/old.exe).Length) new $((Get-Item dist/new.exe).Length)" | Tee-Object -Append out/results.txt
# the same data for both
Run (Get-ChildItem dist/portable -Recurse -Filter OrderStudio.exe).FullName seed-demo
Get-ChildItem $roam -Recurse -File | Select-Object -ExpandProperty FullName
Run dist/old.exe /S; $null = Wait-Window; Start-Sleep 5
Measure-App old-2.3.1
Stop-App; Get-ChildItem $dir -Recurse -File | ForEach-Object { $_.FullName.Substring($dir.Length + 1) } | Out-File out/old-files.txt
# update over it, as the app does
Start-Process $exe; $null = Wait-Window; Start-Sleep 5
Run dist/new.exe /S; $null = Wait-Window; Start-Sleep 5
Get-ChildItem $dir -Recurse -File | ForEach-Object { $_.FullName.Substring($dir.Length + 1) } | Tee-Object out/new-files.txt
Get-ChildItem $roam | Out-File out/roaming.txt
Measure-App new-3.0.0
$t = [Diagnostics.Stopwatch]::StartNew(); $p = Start-Process $exe -PassThru; $null = $p.WaitForExit(20000); "second start ended after $($t.ElapsedMilliseconds) ms; processes: $((Procs).Count)" | Tee-Object -Append out/results.txt
# a Claude configuration of 2.x: node + the old script
$env:ORDER_STUDIO_DATA = "$roam\data"
$q = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}' + "`n" + '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_overview","arguments":{}}}' + "`n"
$q | node "$dir\resources\mcp\order-studio-mcp.cjs" | Out-File out/mcp.txt
Get-Content out/mcp.txt | ForEach-Object { $_.Substring(0, [math]::Min(300, $_.Length)) }
Stop-App
Run "$dir\Uninstall.exe" /S; Start-Sleep 5; "left after uninstall: $(Test-Path $dir)  data kept: $(Test-Path "$roam\data")" | Tee-Object -Append out/results.txt
