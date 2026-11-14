# Mide el arranque y la memoria en reposo de una de las dos apps.
# La app debe lanzarse con su puerto de depuracion remota (ver LEEME.md).
# Uso: medir.ps1 -App electron|tauri -Comando { ... lanza la app ... }
param([string]$App, [scriptblock]$Comando)
$port = if ($App -eq 'electron') { 9222 } else { 9223 }
$raiz = if ($App -eq 'electron') { 'electron' } else { 'metaldaze-launcher' }

function Arbol([int[]]$ids) {
    $todos = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name
    $vistos = New-Object System.Collections.Generic.HashSet[int]
    $cola = New-Object System.Collections.Generic.Queue[int]
    foreach ($id in $ids) { $cola.Enqueue($id) }
    while ($cola.Count) {
        $id = $cola.Dequeue()
        if (-not $vistos.Add($id)) { continue }
        foreach ($h in $todos | Where-Object { $_.ParentProcessId -eq $id }) { $cola.Enqueue([int]$h.ProcessId) }
    }
    $vistos
}

$antes = @((Get-Process $raiz -ErrorAction SilentlyContinue).Id)
$t0 = Get-Date
& $Comando
$listo = $null
while (((Get-Date) - $t0).TotalSeconds -lt 60) {
    try {
        $r = Invoke-RestMethod "http://127.0.0.1:$port/json" -TimeoutSec 1
        $pagina = $r | Where-Object { $_.url -like '*launcher.html*' } | Select-Object -First 1
        if ($pagina) { if (-not $ventana) { $ventana = ((Get-Date) - $t0).TotalSeconds } }
    } catch { }
    if ($ventana -and -not $listo) {
        $env:Path = "$env:ProgramFiles\nodejs;" + $env:Path
        $o = node "$PSScriptRoot\cdp.mjs" $port launcher.html --front no --eval "document.querySelector('.panel.active') ? 'si' : 'no'" 2>$null | Out-String
        if ($o -match 'si') { $listo = ((Get-Date) - $t0).TotalSeconds; break }
    }
    Start-Sleep -Milliseconds 150
}
Start-Sleep -Seconds 20
$nuevos = @((Get-Process $raiz -ErrorAction SilentlyContinue).Id | Where-Object { $antes -notcontains $_ })
$ids = Arbol $nuevos
$procs = Get-Process | Where-Object { $ids.Contains($_.Id) }
"{0}: ventana cargada a los {1:N1} s; pantalla util a los {2:N1} s; en reposo {3} procesos, {4:N0} MB de memoria privada ({5:N0} MB de conjunto de trabajo)" -f $App, $ventana, $listo, $procs.Count, (($procs | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB), (($procs | Measure-Object WorkingSet64 -Sum).Sum / 1MB)
$procs | Group-Object Name | ForEach-Object { "   {0,-22} x{1}  {2,6:N0} MB" -f $_.Name, $_.Count, (($_.Group | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB) }
