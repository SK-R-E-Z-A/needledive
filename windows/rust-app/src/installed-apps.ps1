$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$items = [Collections.Generic.List[object]]::new()
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($app in @(Get-StartApps)) {
    if ($app.Name -and $app.AppID -and $seen.Add($app.Name.Trim())) {
        $items.Add(@{ Name = $app.Name.Trim(); AppID = $app.AppID; Executable = $false })
    }
}
foreach ($root in @(
    'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths',
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\App Paths',
    'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths'
)) {
    if (-not (Test-Path -LiteralPath $root)) { continue }
    foreach ($key in @(Get-ChildItem -LiteralPath $root -ErrorAction SilentlyContinue)) {
        $target = [Environment]::ExpandEnvironmentVariables([string]$key.GetValue('')).Trim().Trim('"')
        if ($target -and $target.EndsWith('.exe', [StringComparison]::OrdinalIgnoreCase) -and
            (Test-Path -LiteralPath $target -PathType Leaf)) {
            $name = [IO.Path]::GetFileNameWithoutExtension($key.PSChildName)
            if ($name -and $seen.Add($name)) {
                $items.Add(@{ Name = $name; AppID = $target; Executable = $true })
            }
        }
    }
}
ConvertTo-Json -InputObject @($items.ToArray()) -Compress
