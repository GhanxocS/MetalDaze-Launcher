# Compila el instalador de Windows firmado y genera latest.json, el archivo
# que consulta el actualizador de Tauri. NO publica nada: deja los archivos
# listos en tools/publicar/salida/ para subirlos a mano a una versión de GitHub.
#
# Uso (terminal nueva, desde la raíz del repositorio):
#   powershell -File tools/publicar/preparar-version.ps1 [-Notas "Qué cambia"]
#
# Requisitos:
# - La clave privada del actualizador en %USERPROFILE%\.tauri\metaldaze-launcher-v2.key
#   (o su ruta en la variable MD_CLAVE_FIRMA). Sin esa clave, las versiones ya
#   instaladas no aceptarán la actualización.
# - Haber subido antes la versión en tauri/src-tauri/tauri.conf.json y Cargo.toml.
param([string]$Notas = '')
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$clave = if ($env:MD_CLAVE_FIRMA) { $env:MD_CLAVE_FIRMA } else { "$env:USERPROFILE\.tauri\metaldaze-launcher-v2.key" }
if (-not (Test-Path $clave)) { throw "No se encuentra la clave de firma: $clave" }

$conf = Get-Content "$raiz\tauri\src-tauri\tauri.conf.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$version = $conf.version
$repo = 'GhanxocS/MetalDaze-Launcher'

$env:TAURI_SIGNING_PRIVATE_KEY = [IO.File]::ReadAllText($clave)
if ($null -eq $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = '' }
Push-Location "$raiz\tauri"
try { npx tauri build; if ($LASTEXITCODE -ne 0) { throw 'la compilación falló' } } finally { Pop-Location }

$nsis = "$raiz\tauri\src-tauri\target\release\bundle\nsis"
$instalador = Get-ChildItem $nsis -Filter "*_${version}_x64-setup.exe" | Select-Object -First 1
if (-not $instalador) { throw "No se generó el instalador de la versión $version" }
$firma = [IO.File]::ReadAllText("$($instalador.FullName).sig").Trim()

# GitHub sustituye los espacios del nombre por puntos al subir el archivo.
$nombrePublicado = $instalador.Name -replace ' ', '.'
$salida = "$PSScriptRoot\salida"
New-Item -ItemType Directory -Force $salida | Out-Null
Copy-Item $instalador.FullName "$salida\$nombrePublicado" -Force

$latest = [ordered]@{
    version   = $version
    notes     = $Notas
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            signature = $firma
            url       = "https://github.com/$repo/releases/download/v$version/$nombrePublicado"
        }
    }
}
[IO.File]::WriteAllText("$salida\latest.json", ($latest | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))

"Versión $version preparada en $salida"
"  $nombrePublicado ({0:N1} MB)" -f ($instalador.Length / 1MB)
"  latest.json"
"Para publicar: crear en GitHub la versión v$version y subir esos dos archivos."
