param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("list", "click", "type")]
    [string]$Mode,
    [string]$TargetName = "",
    [string]$InputText = "",
    [int]$SkipPid = 0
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

if ($Mode -eq "click") {
    if (-not $query) {
        Write-Output (@{ ok = $false; message = "Name the button or element to click." } | ConvertTo-Json -Compress)
        exit 0
    }
    $cands = Get-Candidates $clickTypes
    $matches = @($cands | Where-Object { (Normalize-Text $_.Current.Name) -eq $query })
    if ($matches.Count -eq 0) {
        $matches = @($cands | Where-Object { (Normalize-Text $_.Current.Name) -like "*$query*" })
    }
    if ($matches.Count -eq 0) {
        Write-Output (@{ ok = $false; message = "No visible element matches '$TargetName' in $winTitle." } | ConvertTo-Json -Compress)
        exit 0
    }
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
            Write-Output (@{ ok = $false; message = "Element '$label' does not support direct clicking." } | ConvertTo-Json -Compress)
            exit 0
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
