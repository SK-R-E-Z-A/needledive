$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$root = $env:NEEDLEDIVE_DATA
$manifestPath = Join-Path $root 'models/versions.json'
$versions = @{}
if (Test-Path -LiteralPath $manifestPath) {
    $stored = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
    foreach ($property in $stored.PSObject.Properties) { $versions[$property.Name] = $property.Value }
}
$updates = @()
foreach ($name in @('whistle', 'needle3')) {
    $metadata = Invoke-RestMethod -Uri "https://huggingface.co/api/models/Cactus-Compute/$name" -TimeoutSec 20
    $revision = $metadata.sha
    $modelPath = Join-Path $root "models/$name.cact"
    if ($versions[$name] -ne $revision -or !(Test-Path -LiteralPath $modelPath)) {
        $updates += $name
        if ($env:NEEDLEDIVE_UPDATE_MODE -eq 'download') {
            $folder = Join-Path $root 'models'
            [System.IO.Directory]::CreateDirectory($folder) | Out-Null
            $destination = Join-Path $folder "$name.cact"
            $partial = "$destination.part"
            try {
                Invoke-WebRequest -UseBasicParsing -Uri "https://huggingface.co/Cactus-Compute/$name/resolve/$revision/$name.cact" -OutFile $partial -TimeoutSec 180
                if ((Get-Item -LiteralPath $partial).Length -eq 0) { throw 'Empty model download' }
                Move-Item -LiteralPath $partial -Destination $destination -Force
                $versions[$name] = $revision
                $versions | ConvertTo-Json | Set-Content -LiteralPath $manifestPath -Encoding UTF8
            } finally {
                if (Test-Path -LiteralPath $partial) { Remove-Item -LiteralPath $partial }
            }
        }
    }
}
@{ updates = @($updates); mode = $env:NEEDLEDIVE_UPDATE_MODE } | ConvertTo-Json -Compress
