param(
    [string]$Version = "0.1.0",
    [switch]$UseDebug
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
$ReleaseExe = Join-Path $RootDir "src-tauri\target\release\seroma.exe"
$DebugExe = Join-Path $RootDir "src-tauri\target\debug\seroma.exe"

if (-not $UseDebug -and (Test-Path $ReleaseExe)) {
    $SourceExe = $ReleaseExe
    $ProfileTag = "release"
} elseif (Test-Path $DebugExe) {
    $SourceExe = $DebugExe
    $ProfileTag = "debug"
} else {
    throw "Executavel seroma.exe nao encontrado. Rode 'npm run tauri -- build --no-bundle' ou '--debug --no-bundle' antes."
}

$OutDir = Join-Path $RootDir "dist-release"
$StageDir = Join-Path $OutDir "SEROMA-Portable-win-x64"
$ZipPath = Join-Path $OutDir "SEROMA-$Version-Portable-win-x64.zip"
$HashFile = Join-Path $OutDir "SHA256SUMS.txt"

if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
New-Item -ItemType Directory -Force -Path (Join-Path $StageDir "seroma-data") | Out-Null

Copy-Item -LiteralPath $SourceExe -Destination (Join-Path $StageDir "seroma.exe")
Copy-Item -LiteralPath (Join-Path $RootDir "README.md") -Destination (Join-Path $StageDir "README.md")

@"
SEROMA — Modo Portatil Ativo
Enquanto este arquivo (ou a pasta seroma-data\) existir ao lado do seroma.exe,
o SEROMA salva todo o banco de dados (favoritos, pastas virtuais, idioma e cache)
dentro de seroma-data\, pronto para levar em pendrive ou HD externo.
"@ | Set-Content -Encoding UTF8 (Join-Path $StageDir "portable.txt")

Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal

$ExeHash = (Get-FileHash -Algorithm SHA256 (Join-Path $StageDir "seroma.exe")).Hash.ToLower()
$ZipHash = (Get-FileHash -Algorithm SHA256 $ZipPath).Hash.ToLower()

@"
$ZipHash  SEROMA-$Version-Portable-win-x64.zip
$ExeHash  seroma.exe ($ProfileTag)
"@ | Set-Content -Encoding UTF8 $HashFile

Write-Host "Pacote portatil gerado com sucesso ($ProfileTag):"
Write-Host "  Pasta: $StageDir"
Write-Host "  ZIP:   $ZipPath"
Write-Host "  SHA:   $HashFile"
