# Captura todas las vistas de una de las dos apps, con su ventana por encima de
# las demas (una ventana tapada deja de dibujar y la captura se cuelga).
# Uso: capturar.ps1 -App electron|tauri
param([string]$App, [string]$Prefix)
if (-not $Prefix) { $Prefix = $App }
$sp = Split-Path -Parent $MyInvocation.MyCommand.Path
$env:Path = "$env:ProgramFiles\nodejs;" + $env:Path
$port = if ($App -eq 'electron') { 9222 } else { 9223 }
$procName = if ($App -eq 'electron') { 'electron' } else { 'metaldaze-launcher' }

Add-Type -Namespace Md -Name Win -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
public delegate bool EnumProc(IntPtr h, IntPtr l);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
'@

$pids = @((Get-Process $procName -ErrorAction SilentlyContinue).Id)
$script:found = [IntPtr]::Zero
$cb = [Md.Win+EnumProc]{ param($h, $l)
    $p = 0; [void][Md.Win]::GetWindowThreadProcessId($h, [ref]$p)
    if ($pids -contains [int]$p -and [Md.Win]::IsWindowVisible($h)) {
        $sb = New-Object Text.StringBuilder 256; [void][Md.Win]::GetWindowText($h, $sb, 256)
        if ($sb.ToString() -eq 'MetalDaze-Launcher') { $script:found = $h }
    }
    $true }
[void][Md.Win]::EnumWindows($cb, [IntPtr]::Zero)
if ($script:found -eq [IntPtr]::Zero) { "No se encontro la ventana de $App"; return }
$TOPMOST = [IntPtr](-1); $NOTOPMOST = [IntPtr](-2); $flags = 0x0001 -bor 0x0002 -bor 0x0040  # NOSIZE | NOMOVE | SHOWWINDOW
[void][Md.Win]::ShowWindow($script:found, 9)  # SW_RESTORE
[void][Md.Win]::SetWindowPos($script:found, $TOPMOST, 0, 0, 0, 0, $flags)
Start-Sleep -Milliseconds 800

$steps = @(
  @('home', "document.getElementById('nav-home').click(); document.visibilityState"),
  @('skins', "document.getElementById('nav-skins').click(); 'ok'"),
  @('descubrir', "document.getElementById('nav-discover').click(); 'ok'"),
  @('noticias', "document.getElementById('all-news-link').click(); 'ok'"),
  @('media', "document.getElementById('nav-media').click(); 'ok'"),
  @('settings-cuentas', "document.getElementById('nav-home').click(); document.querySelector('.settings-btn').click(); 'ok'"),
  @('settings-java', "document.querySelector('#java').click(); 'ok'"),
  @('settings-apariencia', "document.querySelector('#appearance').click(); 'ok'"),
  @('settings-integraciones', "document.querySelector('#integrations').click(); 'ok'"),
  @('settings-almacenamiento', "document.querySelector('#storage').click(); 'ok'"),
  @('settings-juego', "document.querySelector('#game').click(); 'ok'"),
  @('settings-acerca', "document.querySelector('#about').click(); 'ok'")
)
foreach ($step in $steps) {
    $out = node "$sp\cdp.mjs" $port launcher.html --front no --eval $step[1] --wait 1500 --shot "$sp\shots\$Prefix-$($step[0]).png" 2>&1 | Out-String
    if ($out -notmatch 'captura') { "FALLO $App $($step[0]): $out" } elseif ($step[0] -eq 'home') { "$App home: " + (($out -split "`n")[0]).Trim() }
}
# Volver a Inicio y quitar el "siempre visible"
node "$sp\cdp.mjs" $port launcher.html --front no --eval "document.querySelector('.tab-back-btn').click(); 'ok'" | Out-Null
[void][Md.Win]::SetWindowPos($script:found, $NOTOPMOST, 0, 0, 0, 0, $flags)
"$App listo"
