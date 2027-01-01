param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("list", "click", "first_video", "type", "form_fields", "fill")]
    [string]$Mode,
    [string]$TargetName = "",
    [string]$InputText = "",
    [int]$SkipPid = 0,
    [string]$PayloadJson = ""
)

$ErrorActionPreference = "Stop"

Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class WinUiaHelper {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extraInfo);
    public static void ClickAt(int x, int y) {
        SetCursorPos(x, y);
        System.Threading.Thread.Sleep(40);
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(40);
        mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
    }
}
"@

function Get-TargetWindow {
    $fg = [WinUiaHelper]::GetForegroundWindow()
    if ($fg -ne [IntPtr]::Zero) {
        $pidOut = [uint32]0
        [void][WinUiaHelper]::GetWindowThreadProcessId($fg, [ref]$pidOut)
        if ($SkipPid -eq 0 -or $pidOut -ne $SkipPid) {
            return $fg
        }
    }
    $script:found = [IntPtr]::Zero
    $cb = [WinUiaHelper+EnumWindowsProc]{
        param($hWnd, $lParam)
        if (-not [WinUiaHelper]::IsWindowVisible($hWnd)) { return $true }
        if ([WinUiaHelper]::GetWindowTextLength($hWnd) -le 0) { return $true }
        $pidOut = [uint32]0
        [void][WinUiaHelper]::GetWindowThreadProcessId($hWnd, [ref]$pidOut)
        if ($SkipPid -ne 0 -and $pidOut -eq $SkipPid) { return $true }
        $script:found = $hWnd
        return $false
    }
    [void][WinUiaHelper]::EnumWindows($cb, [IntPtr]::Zero)
    return $script:found
}

function Normalize-Text([string]$s) {
    if (-not $s) { return "" }
    return ($s -replace '[^a-zA-Z0-9]+', ' ').Trim().ToLower()
}

function Get-MatchScore([string]$name, [string]$query) {
    $n = Normalize-Text $name
    if (-not $n) { return 0 }
    if ($n -eq $query) { return 100 }
    # One- and two-letter queries ("C", "OK") must match exactly or by token;
    # substring matching would pick unrelated names like "Cancel".
    if ($query.Length -ge 3 -and $n -like "*$query*") { return 80 }
    $qt = @($query.Split(' ') | Where-Object { $_ })
    $nt = @($n.Split(' ') | Where-Object { $_ })
    $score = 0
    foreach ($q in $qt) {
        $best = 0
        foreach ($t in $nt) {
            if ($t -eq $q) { $best = [Math]::Max($best, 10) }
            elseif ($q.Length -ge 4 -and ($t.StartsWith($q) -or $q.StartsWith($t))) { $best = [Math]::Max($best, 7) }
            elseif ($q.Length -ge 4 -and $t.Length -ge 4 -and $t.Substring(0, 4) -eq $q.Substring(0, 4)) { $best = [Math]::Max($best, 5) }
        }
        if ($best -eq 0) { return 0 }
        $score += $best
    }
    return $score
}

function Get-TextHint($el) {
    $parts = @()
    try {
        foreach ($v in @($el.Current.Name, $el.Current.HelpText, $el.Current.AutomationId)) {
            if ($v) {
                $t = ([string]$v).Trim()
                if ($t) { $parts += $t }
            }
        }
    } catch { }
    try {
        $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
        $sib = $walker.GetPreviousSibling($el)
        $steps = 0
        while ($sib -ne $null -and $steps -lt 3) {
            $name = $sib.Current.Name
            if ($name) {
                $name = ([string]$name).Trim()
                if ($name -and $name.Length -le 80) { $parts = @($name) + $parts }
            }
            $sib = $walker.GetPreviousSibling($sib)
            $steps++
        }
        $parent = $walker.GetParent($el)
        if ($parent -ne $null) {
            $psib = $walker.GetPreviousSibling($parent)
            if ($psib -ne $null -and $psib.Current.Name) {
                $pn = ([string]$psib.Current.Name).Trim()
                if ($pn -and $pn.Length -le 80) { $parts = @($pn) + $parts }
            }
        }
    } catch { }
    $seen = @{}
    $unique = @()
    foreach ($p in $parts) {
        $key = $p.ToLower()
        if (-not $seen.ContainsKey($key)) { $seen[$key] = $true; $unique += $p }
    }
    $hint = ($unique -join " ")
    if ($hint.Length -gt 200) { $hint = $hint.Substring(0, 200) }
    return $hint
}

function Get-FormFieldList {
    $cond = New-Object System.Windows.Automation.OrCondition(@(
        (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)),
        (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::ComboBox))
    ))
    $all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)
    $out = @()
    $limit = [Math]::Min($all.Count, 600)
    for ($i = 0; $i -lt $limit; $i++) {
        if ($out.Count -ge 80) { break }
        $el = $all.Item($i)
        try {
            if ($el.Current.IsOffscreen -or -not $el.Current.IsEnabled) { continue }
            if ($el.Current.IsPassword) { continue }
            $valPat = $null
            if (-not $el.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$valPat)) { continue }
            if ($valPat.Current.IsReadOnly) { continue }
            $value = ""
            try { $value = [string]$valPat.Current.Value } catch { }
            if ($value.Length -gt 500) { $value = $value.Substring(0, 500) }
            $role = $el.Current.ControlType.ProgrammaticName -replace '^ControlType\.', ''
            $out += [PSCustomObject]@{ index = $out.Count; hint = (Get-TextHint $el); value = $value; role = $role; element = $el }
        } catch { continue }
    }
    return $out
}

$hwnd = Get-TargetWindow
if ($hwnd -eq [IntPtr]::Zero) {
    Write-Output (@{ ok = $false; message = "No target window found." } | ConvertTo-Json -Compress)
    exit 0
}

$root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
$winTitle = $root.Current.Name

$clickTypes = @(
    [System.Windows.Automation.ControlType]::Button,
    [System.Windows.Automation.ControlType]::Hyperlink,
    [System.Windows.Automation.ControlType]::MenuItem,
    [System.Windows.Automation.ControlType]::TabItem,
    [System.Windows.Automation.ControlType]::ListItem,
    [System.Windows.Automation.ControlType]::CheckBox,
    [System.Windows.Automation.ControlType]::RadioButton,
    [System.Windows.Automation.ControlType]::SplitButton
)

$inputTypes = @(
    [System.Windows.Automation.ControlType]::Edit,
    [System.Windows.Automation.ControlType]::Document,
    [System.Windows.Automation.ControlType]::ComboBox
)

function Get-Candidates($types) {
    $conds = $types | ForEach-Object {
        New-Object System.Windows.Automation.PropertyCondition(
            [System.Windows.Automation.AutomationElement]::ControlTypeProperty, $_
        )
    }
    $orCond = New-Object System.Windows.Automation.OrCondition($conds)
    $all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $orCond)
    $items = @()
    $limit = [Math]::Min($all.Count, 400)
    for ($i = 0; $i -lt $limit; $i++) {
        $el = $all.Item($i)
        try {
            if ($el.Current.IsOffscreen -or -not $el.Current.IsEnabled) { continue }
            $name = $el.Current.Name
            if (-not $name) { continue }
            $items += $el
        } catch {
            continue
        }
    }
    return $items
}

if ($Mode -eq "list") {
    $results = @()
    foreach ($el in (Get-Candidates ($clickTypes + $inputTypes))) {
        $role = $el.Current.ControlType.ProgrammaticName -replace '^ControlType\.', ''
        $name = $el.Current.Name.Trim()
        if ($name.Length -gt 80) { $name = $name.Substring(0, 80) }
        $results += [PSCustomObject]@{ role = $role; name = $name }
        if ($results.Count -ge 40) { break }
    }
    Write-Output (@{ ok = $true; window = $winTitle; elements = $results } | ConvertTo-Json -Compress -Depth 4)
    exit 0
}

$query = Normalize-Text $TargetName

if ($Mode -eq "first_video") {
    $navNames = @(
        "home", "shorts", "subscriptions", "you", "history", "playlists", "watch later",
        "liked videos", "your videos", "downloads", "explore", "trending", "music",
        "gaming", "news", "sport", "sports", "library", "settings", "sign in", "sign up",
        "help", "send feedback", "terms", "privacy", "policy", "contact", "about",
        "press", "copyright", "creators", "advertise", "developers",
        "more from youtube", "youtube premium", "youtube music", "youtube kids",
        "show more", "show less", "skip to content", "skip navigation", "search",
        "voice search", "create", "notifications", "upload", "sign in to youtube",
        "movies tv", "live", "live now", "shorts feed", "youtube home", "back",
        "forward", "reload", "close"
    )
    $linkCond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::Hyperlink
    )
    $allLinks = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $linkCond)
    $linkLimit = [Math]::Min($allLinks.Count, 900)
    $cands = @()
    for ($i = 0; $i -lt $linkLimit; $i++) {
        $el = $allLinks.Item($i)
        try {
            if ($el.Current.IsOffscreen -or -not $el.Current.IsEnabled) { continue }
            $name = ([string]$el.Current.Name).Trim()
            if ($name.Length -lt 4) { continue }
            if ($navNames -contains (Normalize-Text $name)) { continue }
            $rect = $el.Current.BoundingRectangle
            if ([double]::IsInfinity($rect.X) -or [double]::IsInfinity($rect.Y) -or $rect.Width -le 0 -or $rect.Height -le 0) { continue }
            $strong = ($name -match '(?i)\bviews?\b') -or ($name -match '(?i)\b(second|minute|hour|day|week|month|year)s?\s+ago\b') -or ($name -match '\d{1,2}:\d{2}')
            $cands += [PSCustomObject]@{ el = $el; name = $name; top = [int][Math]::Round($rect.Y); left = [int][Math]::Round($rect.X); strong = $strong }
        } catch { continue }
    }
    $picked = $null
    $strongCands = @($cands | Where-Object { $_.strong } | Sort-Object top, left)
    if ($strongCands.Count -gt 0) {
        $picked = $strongCands[0]
    } else {
        $longCands = @($cands | Where-Object { $_.name.Length -ge 12 } | Sort-Object top, left)
        if ($longCands.Count -gt 0) { $picked = $longCands[0] }
    }
    if ($null -eq $picked) {
        Write-Output (@{ ok = $false; message = "No video link found in $winTitle. Open the videos in your browser first." } | ConvertTo-Json -Compress)
        exit 0
    }
    $el = $picked.el
    $label = $picked.name
    if ($label.Length -gt 70) { $label = $label.Substring(0, 70) + "..." }
    try {
        $pat = $null
        if ($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pat)) {
            $pat.Invoke()
        } elseif ($el.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pat)) {
            $pat.Select()
        } else {
            $rect = $el.Current.BoundingRectangle
            $cx = [int]($rect.X + $rect.Width / 2)
            $cy = [int]($rect.Y + $rect.Height / 2)
            [WinUiaHelper]::ClickAt($cx, $cy)
        }
        Write-Output (@{ ok = $true; message = "Playing '$label' in $winTitle." } | ConvertTo-Json -Compress)
    } catch {
        Write-Output (@{ ok = $false; message = "Could not play '$label': $($_.Exception.Message)" } | ConvertTo-Json -Compress)
    }
    exit 0
}

if ($Mode -eq "click") {
    if (-not $query) {
        Write-Output (@{ ok = $false; message = "Name the button or element to click." } | ConvertTo-Json -Compress)
        exit 0
    }
    $cands = Get-Candidates $clickTypes
    $scored = @()
    foreach ($c in $cands) {
        $score = Get-MatchScore ([string]$c.Current.Name) $query
        if ($score -gt 0) { $scored += [PSCustomObject]@{ el = $c; score = $score } }
    }
    if ($scored.Count -eq 0) {
        Write-Output (@{ ok = $false; message = "No visible element matches '$TargetName' in $winTitle." } | ConvertTo-Json -Compress)
        exit 0
    }
    $bestScore = ($scored | Measure-Object -Property score -Maximum).Maximum
    $matches = @($scored | Where-Object { $_.score -eq $bestScore } | ForEach-Object { $_.el })
    if ($matches.Count -gt 1) {
        $names = ($matches | Select-Object -First 4 | ForEach-Object { $_.Current.Name }) -join ", "
        Write-Output (@{ ok = $false; message = "Several elements match '$TargetName': $names. Be more specific." } | ConvertTo-Json -Compress)
        exit 0
    }
    $el = $matches[0]
    $label = $el.Current.Name
    try {
        $pat = $null
        if ($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pat)) {
            $pat.Invoke()
        } elseif ($el.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pat)) {
            $pat.Select()
        } elseif ($el.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pat)) {
            $pat.Toggle()
        } else {
            $rect = $el.Current.BoundingRectangle
            if ([double]::IsInfinity($rect.X) -or $rect.Width -le 0 -or $rect.Height -le 0) {
                Write-Output (@{ ok = $false; message = "Element '$label' does not support direct clicking." } | ConvertTo-Json -Compress)
                exit 0
            }
            $cx = [int]($rect.X + $rect.Width / 2)
            $cy = [int]($rect.Y + $rect.Height / 2)
            [WinUiaHelper]::ClickAt($cx, $cy)
        }
        Write-Output (@{ ok = $true; message = "Clicked '$label' in $winTitle." } | ConvertTo-Json -Compress)
    } catch {
        Write-Output (@{ ok = $false; message = "Could not click '$label': $($_.Exception.Message)" } | ConvertTo-Json -Compress)
    }
    exit 0
}

if ($Mode -eq "type") {
    $targetEl = $null
    if (-not $query) {
        $focused = [System.Windows.Automation.AutomationElement]::FocusedElement
        if ($focused -ne $null) { $targetEl = $focused }
    } else {
        $cands = Get-Candidates $inputTypes
        $matches = @($cands | Where-Object { (Normalize-Text $_.Current.Name) -eq $query })
        if ($matches.Count -eq 0) {
            $matches = @($cands | Where-Object { (Normalize-Text $_.Current.Name) -like "*$query*" })
        }
        if ($matches.Count -eq 0) {
            Write-Output (@{ ok = $false; message = "No text box matches '$TargetName' in $winTitle." } | ConvertTo-Json -Compress)
            exit 0
        }
        if ($matches.Count -gt 1) {
            $names = ($matches | Select-Object -First 4 | ForEach-Object { $_.Current.Name }) -join ", "
            Write-Output (@{ ok = $false; message = "Several text boxes match '$TargetName': $names. Be more specific." } | ConvertTo-Json -Compress)
            exit 0
        }
        $targetEl = $matches[0]
    }
    if ($null -eq $targetEl) {
        Write-Output (@{ ok = $false; message = "No focused text box found in $winTitle." } | ConvertTo-Json -Compress)
        exit 0
    }
    $label = if ($targetEl.Current.Name) { $targetEl.Current.Name } else { "text box" }
    try {
        $valPat = $null
        if ($targetEl.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$valPat) -and -not $valPat.Current.IsReadOnly) {
            $valPat.SetValue($InputText)
        } else {
            $targetEl.SetFocus()
            Start-Sleep -Milliseconds 120
            $escaped = [System.Text.RegularExpressions.Regex]::Replace($InputText, '([+^%~(){}\[\]])', '{$1}')
            [System.Windows.Forms.SendKeys]::SendWait($escaped)
        }
        Write-Output (@{ ok = $true; message = "Typed into '$label' in $winTitle." } | ConvertTo-Json -Compress)
    } catch {
        Write-Output (@{ ok = $false; message = "Could not type into '$label': $($_.Exception.Message)" } | ConvertTo-Json -Compress)
    }
    exit 0
}

if ($Mode -eq "form_fields") {
    $fields = @(Get-FormFieldList)
    $items = @($fields | ForEach-Object { [PSCustomObject]@{ index = $_.index; hint = $_.hint; value = $_.value; role = $_.role } })
    Write-Output (@{ ok = $true; window = $winTitle; fields = $items } | ConvertTo-Json -Compress -Depth 5)
    exit 0
}

if ($Mode -eq "fill") {
    if (-not $PayloadJson) {
        Write-Output (@{ ok = $false; message = "No fill data provided." } | ConvertTo-Json -Compress)
        exit 0
    }
    $entries = @()
    try { $entries = @($PayloadJson | ConvertFrom-Json) } catch {
        Write-Output (@{ ok = $false; message = "Invalid fill data." } | ConvertTo-Json -Compress)
        exit 0
    }
    $fields = @(Get-FormFieldList)
    $filled = @()
    $failed = @()
    foreach ($entry in $entries) {
        $idx = [int]$entry.index
        $value = [string]$entry.value
        $field = $null
        foreach ($f in $fields) { if ($f.index -eq $idx) { $field = $f; break } }
        if ($null -eq $field) { $failed += "field $($idx + 1)"; continue }
        $label = if ($field.hint) { $field.hint } else { "field $($idx + 1)" }
        if ($label.Length -gt 40) { $label = $label.Substring(0, 40) }
        try {
            $el = $field.element
            $pat = $null
            if ($el.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pat)) {
                $pat.SetValue($value)
                $got = [string]$pat.Current.Value
                if ($got -eq $value) { $filled += $label } else { $failed += $label }
            } else {
                $el.SetFocus()
                Start-Sleep -Milliseconds 120
                [System.Windows.Forms.SendKeys]::SendWait('^a')
                $escaped = [System.Text.RegularExpressions.Regex]::Replace($value, '([+^%~(){}\[\]])', '{$1}')
                [System.Windows.Forms.SendKeys]::SendWait($escaped)
                $filled += $label
            }
        } catch { $failed += $label }
        Start-Sleep -Milliseconds 60
    }
    $ok = $filled.Count -gt 0
    $msg = if ($ok) { "Filled $($filled.Count) field(s) in $winTitle." } else { "Could not fill any fields in $winTitle." }
    Write-Output (@{ ok = $ok; message = $msg; filled = @($filled); failed = @($failed) } | ConvertTo-Json -Compress -Depth 4)
    exit 0
}
