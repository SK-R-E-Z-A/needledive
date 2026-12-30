param([string]$Color = "")
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Ocr.OcrEngine, Windows.Foundation, ContentType = WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder, Windows.Foundation, ContentType = WindowsRuntime]
$null = [Windows.Graphics.Imaging.SoftwareBitmap, Windows.Foundation, ContentType = WindowsRuntime]
$null = [Windows.Storage.Streams.InMemoryRandomAccessStream, Windows.Storage.Streams, ContentType = WindowsRuntime]
Add-Type -TypeDefinition @"
using System;
using System.Drawing;
public static class ColorBlobFinder {
    static bool Matches(Color c, string name) {
        int r = c.R, g = c.G, b = c.B;
        int mx = Math.Max(r, Math.Max(g, b));
        int mn = Math.Min(r, Math.Min(g, b));
        int d = mx - mn;
        switch (name) {
            case "red": return r >= 130 && d >= 55 && r == mx;
            case "green": return g >= 110 && d >= 40 && g == mx;
            case "blue": return b >= 120 && d >= 45 && b == mx;
            case "yellow": return r >= 150 && g >= 130 && b <= 130 && Math.Abs(r - g) <= 90 && d >= 40;
            case "orange": return r >= 160 && g >= 70 && g <= 195 && b <= 115 && r - g >= 35;
            case "purple": return r >= 90 && b >= 90 && g < Math.Min(r, b) * 0.85 && Math.Abs(r - b) <= 90;
            case "pink": return r >= 170 && b >= 120 && r - g >= 35 && b - g >= 10;
            default: return false;
        }
    }
    public static object Find(Bitmap bmp, string name) {
        int cell = 8;
        int cw = (bmp.Width + cell - 1) / cell;
        int ch = (bmp.Height + cell - 1) / cell;
        bool[] hit = new bool[cw * ch];
        for (int cy = 0; cy < ch; cy++) {
            for (int cx = 0; cx < cw; cx++) {
                int count = 0, total = 0;
                for (int sy = 0; sy < 2; sy++) {
                    for (int sx = 0; sx < 2; sx++) {
                        int px = cx * cell + (sx == 0 ? cell / 4 : (3 * cell) / 4);
                        int py = cy * cell + (sy == 0 ? cell / 4 : (3 * cell) / 4);
                        if (px >= bmp.Width || py >= bmp.Height) continue;
                        total++;
                        if (Matches(bmp.GetPixel(px, py), name)) count++;
                    }
                }
                if (total > 0 && count * 2 >= total) hit[cy * cw + cx] = true;
            }
        }
        bool[] seen = new bool[cw * ch];
        long bestArea = 0;
        int bestX = 0, bestY = 0, bestW = 0, bestH = 0;
        int[] queue = new int[cw * ch];
        for (int i = 0; i < hit.Length; i++) {
            if (!hit[i] || seen[i]) continue;
            int head = 0, tail = 0;
            queue[tail++] = i;
            seen[i] = true;
            int minX = cw, maxX = -1, minY = ch, maxY = -1;
            long area = 0;
            while (head < tail) {
                int cur = queue[head++];
                int x = cur % cw, y = cur / cw;
                area++;
                if (x < minX) minX = x;
                if (x > maxX) maxX = x;
                if (y < minY) minY = y;
                if (y > maxY) maxY = y;
                if (x > 0) { int n = cur - 1; if (hit[n] && !seen[n]) { seen[n] = true; queue[tail++] = n; } }
                if (x + 1 < cw) { int n = cur + 1; if (hit[n] && !seen[n]) { seen[n] = true; queue[tail++] = n; } }
                if (y > 0) { int n = cur - cw; if (hit[n] && !seen[n]) { seen[n] = true; queue[tail++] = n; } }
                if (y + 1 < ch) { int n = cur + cw; if (hit[n] && !seen[n]) { seen[n] = true; queue[tail++] = n; } }
            }
            int w = (maxX - minX + 1) * cell;
            int h = (maxY - minY + 1) * cell;
            if (w >= bmp.Width * 0.9 && h >= bmp.Height * 0.5) continue;
            if (area > bestArea) {
                bestArea = area;
                bestX = minX * cell;
                bestY = minY * cell;
                bestW = w;
                bestH = h;
            }
        }
        long cells = (long)cw * ch;
        if (bestArea < 8 || bestArea > cells * 0.35) return null;
        return new {
            label = name,
            x = bestX + bestW / 2,
            y = bestY + bestH / 2,
            w = bestW,
            h = bestH
        };
    }
}
"@ -ReferencedAssemblies System.Drawing
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and
    $_.GetParameters()[0].ParameterType.Name -eq ('IAsyncOperation' + [char]96 + '1')
} | Select-Object -First 1
function AwaitResult($operation, [Type]$type) {
    $task = $asTask.MakeGenericMethod($type).Invoke($null, @($operation))
    $task.Wait()
    $task.Result
}
Start-Sleep -Milliseconds 120
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bitmap = [System.Drawing.Bitmap]::new($bounds.Width, $bounds.Height)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$stream = [Windows.Storage.Streams.InMemoryRandomAccessStream]::new()
$memory = [System.IO.MemoryStream]::new()
try {
    $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
    $bitmap.Save($memory, [System.Drawing.Imaging.ImageFormat]::Png)
    $memory.Position = 0
    $random = [System.IO.WindowsRuntimeStreamExtensions]::AsRandomAccessStream($memory)
    $decoder = AwaitResult ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($random)) ([Windows.Graphics.Imaging.BitmapDecoder])
    $software = AwaitResult ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
    $engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
    if ($null -eq $engine) { throw 'No Windows OCR language is available.' }
    $result = AwaitResult ($engine.RecognizeAsync($software)) ([Windows.Media.Ocr.OcrResult])
    $words = @()
    foreach ($line in $result.Lines) {
        foreach ($w in $line.Words) {
            $r = $w.BoundingRect
            $words += [PSCustomObject]@{
                text = [string]$w.Text
                x = [int]($bounds.X + $r.X)
                y = [int]($bounds.Y + $r.Y)
                w = [int]$r.Width
                h = [int]$r.Height
            }
        }
    }
    $blob = $null
    if ($Color -and $Color -ne "") {
        $blob = [ColorBlobFinder]::Find($bitmap, $Color.ToLower())
    }
    @{ width = $bounds.Width; height = $bounds.Height; words = @($words); blob = $blob } | ConvertTo-Json -Compress -Depth 5
} finally {
    if ($software) { $software.Dispose() }
    $stream.Dispose(); $memory.Dispose(); $graphics.Dispose(); $bitmap.Dispose()
}