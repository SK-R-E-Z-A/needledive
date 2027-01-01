$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$dir = Join-Path $env:NEEDLEDIVE_DATA 'models/tinyasr'
[System.IO.Directory]::CreateDirectory($dir) | Out-Null
$downloaded = @()
foreach ($name in @('en-es-it-pt.tzf', 'silero_vad.onnx')) {
    $outPath = Join-Path $dir $name
    if (Test-Path -LiteralPath $outPath) { continue }
    $gzPath = $outPath + '.gz'
    $partial = $outPath + '.part'
    try {
        Invoke-WebRequest -UseBasicParsing -Uri ("https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/$name.gz") -OutFile $gzPath -TimeoutSec 600
        $src = [System.IO.File]::OpenRead($gzPath)
        try {
            $gz = New-Object System.IO.Compression.GZipStream($src, [System.IO.Compression.CompressionMode]::Decompress)
            $dst = [System.IO.File]::Create($partial)
            try { $gz.CopyTo($dst) } finally { $dst.Close(); $gz.Close() }
        } finally { $src.Close() }
        if ((Get-Item -LiteralPath $partial).Length -eq 0) { throw "Empty download: $name" }
        Move-Item -LiteralPath $partial -Destination $outPath -Force
        $downloaded += $name
    } finally {
        if (Test-Path -LiteralPath $gzPath) { Remove-Item -LiteralPath $gzPath }
        if (Test-Path -LiteralPath $partial) { Remove-Item -LiteralPath $partial }
    }
}
if ($downloaded.Count -eq 0) { 'TinyASR models already present' } else { 'Downloaded TinyASR models: ' + ($downloaded -join ', ') }
