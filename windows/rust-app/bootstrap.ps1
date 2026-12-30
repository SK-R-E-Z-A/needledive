$ErrorActionPreference = 'Stop'
$root = Join-Path $PSScriptRoot 'data'
$runtime = Join-Path $root 'runtime'
[System.IO.Directory]::CreateDirectory($runtime) | Out-Null
[System.IO.Directory]::CreateDirectory((Join-Path $root 'models')) | Out-Null
$metadata = Invoke-RestMethod 'https://huggingface.co/api/models/Cactus-Compute/cactus'
$url = "https://huggingface.co/Cactus-Compute/cactus/resolve/$($metadata.sha)/releases/4.0.0/windows-x86_64/cactus.exe"
Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile (Join-Path $runtime 'cactus.exe')
$env:NEEDLEDIVE_DATA = $root
$env:NEEDLEDIVE_UPDATE_MODE = 'download'
& (Join-Path $PSScriptRoot 'src/models.ps1')
