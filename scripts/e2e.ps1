# Luch end-to-end check: mouse/keyboard emulation + screenshots.
# Run: pwsh -File scripts\e2e.ps1
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$exe = Join-Path $root "target\debug\luch.exe"
$log = Join-Path $env:LOCALAPPDATA "Luch\luch.log"
$downloads = Join-Path $env:USERPROFILE "Downloads"

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class LuchInput {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, IntPtr extra);
  [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
}
"@

# UI geometry: the layout's logical pixels * screen scale
$scale = [LuchInput]::GetDpiForSystem() / 96.0
function Px([double]$v) { [int][math]::Round($v * $scale) }
$uiPad = Px 6
$uiBtn = Px 26
$uiGap = Px 8
$uiSwatch = Px 18
$uiPanelW = $uiPad * 2 + $uiBtn * 8 + $uiSwatch + $uiGap * 8
$uiPanelH = Px 34

function Stop-Luch {
    Get-Process luch -ErrorAction SilentlyContinue | Stop-Process -Force
    for ($i = 0; $i -lt 30; $i++) {
        if (-not (Get-Process luch -ErrorAction SilentlyContinue)) { break }
        Start-Sleep -Milliseconds 100
    }
    Start-Sleep -Milliseconds 300
}

function Wait-Log {
    param([string]$Pattern, [int]$TimeoutMs = 6000, [int]$FromIndex = -1)
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $TimeoutMs) {
        $lines = Get-Content $log -ErrorAction SilentlyContinue
        if ($lines) {
            $slice = if ($FromIndex -ge 0) { $lines[$FromIndex..($lines.Count - 1)] } else { $lines }
            if ($slice -match $Pattern) { return $true }
        }
        Start-Sleep -Milliseconds 120
    }
    return $false
}

function Start-Luch {
    param([string]$Extra = "--capture")
    Stop-Luch
    $before = (Get-Content $log -ErrorAction SilentlyContinue | Measure-Object).Count
    Start-Process $exe -ArgumentList $Extra
    if (-not (Wait-Log -Pattern "оверлей открыт" -FromIndex $before)) {
        throw "оверлей не открылся за 6 с"
    }
    Start-Sleep -Milliseconds 250
}

function Drag {
    param([int]$x1, [int]$y1, [int]$x2, [int]$y2)
    [LuchInput]::SetCursorPos($x1, $y1) | Out-Null
    Start-Sleep -Milliseconds 120
    [LuchInput]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 80
    for ($i = 1; $i -le 10; $i++) {
        [LuchInput]::SetCursorPos($x1 + ($x2 - $x1) * $i / 10, $y1 + ($y2 - $y1) * $i / 10) | Out-Null
        Start-Sleep -Milliseconds 35
    }
    [LuchInput]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 400
}

function Click {
    param([int]$x, [int]$y)
    [LuchInput]::SetCursorPos($x, $y) | Out-Null
    Start-Sleep -Milliseconds 150
    [LuchInput]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [LuchInput]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 350
}

function Press {
    param([byte]$vk)
    [LuchInput]::keybd_event($vk, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [LuchInput]::keybd_event($vk, 0, 2, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 300
}

function Shot {
    param([string]$Path)
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $bmp.Save($Path)
    $g.Dispose()
    $bmp.Dispose()
}

function Clipboard-ImageSize {
    $cmd = 'Add-Type -AssemblyName System.Windows.Forms; $i=[System.Windows.Forms.Clipboard]::GetImage(); if ($i) { "$($i.Width)x$($i.Height)" } else { "none" }'
    (& powershell.exe -NoProfile -STA -Command $cmd) | Out-String
}

$sx1 = 420; $sy1 = 320; $sx2 = 960; $sy2 = 680
$results = @()

# --- T2: Enter -> clipboard -------------------------------------------------------
try {
    Start-Luch
    Drag $sx1 $sy1 $sx2 $sy2
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $size = (Clipboard-ImageSize).Trim()
    if ($size -eq "$($sx2 - $sx1)x$($sy2 - $sy1)") {
        $results += "T2 копирование: OK — в буфере $size"
    } else {
        $results += "T2 копирование: FAIL — в буфере '$size'"
    }
} catch {
    $results += "T2 копирование: FAIL — $_"
}
Stop-Luch

# --- T3: Ctrl+S -> file -------------------------------------------------------
try {
    $before = @(Get-ChildItem $downloads -Filter "luch_*.png" -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
    Start-Luch
    Drag $sx1 $sy1 $sx2 $sy2
    [LuchInput]::keybd_event(0x11, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [LuchInput]::keybd_event(0x53, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [LuchInput]::keybd_event(0x53, 0, 2, [IntPtr]::Zero)
    [LuchInput]::keybd_event(0x11, 0, 2, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 700
    $new = Get-ChildItem $downloads -Filter "luch_*.png" -ErrorAction SilentlyContinue |
        Where-Object { $before -notcontains $_.Name } | Select-Object -First 1
    if ($new) {
        $results += "T3 сохранение: OK — $($new.Name), $([math]::Round($new.Length / 1kb)) КБ"
    } else {
        $results += "T3 сохранение: FAIL — нового файла нет"
    }
} catch {
    $results += "T3 сохранение: FAIL — $_"
}
Stop-Luch

# --- T4: Esc -> cancel --------------------------------------------------------
try {
    Start-Luch
    Drag $sx1 $sy1 $sx2 $sy2
    Press 0x1B
    if (Wait-Log -Pattern "захват отменён: Esc" -TimeoutMs 3000) {
        $results += "T4 Esc: OK — оверлей закрыт"
    } else {
        $results += "T4 Esc: FAIL — нет записи в логе"
    }
} catch {
    $results += "T4 Esc: FAIL — $_"
}
Stop-Luch

# --- T9/T10: palette and color selection -------------------------------------------
try {
    Start-Luch
    Drag $sx1 $sy1 $sx2 $sy2
    $panelX = $sx2 - $uiPanelW
    $panelY = $sy2 + (Px 6)
    $swatchX = $panelX + $uiPad + 4 * ($uiBtn + $uiGap) + [int]($uiSwatch / 2)
    Click $swatchX ($panelY + [int]($uiPanelH / 2))
    Start-Sleep -Milliseconds 300
    Shot (Join-Path $root "overlay-palette.png")
    Press 0x35
    Start-Sleep -Milliseconds 300
    Shot (Join-Path $root "overlay-palette-green.png")
    $cfg = Get-Content (Join-Path $env:APPDATA "Luch\config.json") -Raw | ConvertFrom-Json
    $results += if ($cfg.color -eq "#22C55E") {
        "T10 цвет: OK — сохранён #22C55E"
    } else {
        "T10 цвет: FAIL — в конфиге $($cfg.color)"
    }
} catch {
    $results += "T9/T10 палитра: FAIL — $_"
}
Stop-Luch

# --- T11: panel above the selection, the palette under the panel ---------------------
# A selection down to the screen's bottom edge: no room for the panel below it, so the
# panel goes above, and the palette must hang right under the panel, inside the selection.
try {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $ty1 = $b.Bottom - 360; $ty2 = $b.Bottom - 2
    Start-Luch
    Drag $sx1 $ty1 $sx2 $ty2
    $panelX = $sx2 - $uiPanelW
    $panelY = $ty1 - (Px 6) - $uiPanelH
    $swatchCx = $panelX + $uiPad + 4 * ($uiBtn + $uiGap) + [int][math]::Floor($uiSwatch / 2)
    Click $swatchCx ($panelY + [int]($uiPanelH / 2))
    Start-Sleep -Milliseconds 300
    Shot (Join-Path $root "overlay-palette-above.png")
    # the palette: centered on the swatch, its top on the selection's top
    $palCell = Px 24; $palGap = Px 7; $palPad = Px 9
    $palW = $palPad * 2 + $palCell * 5 + $palGap * 4
    $palX = $swatchCx - [int][math]::Floor($palW / 2)
    # blue: row 1, column 0
    $cx = $palX + $palPad + [int]($palCell / 2)
    $cy = $ty1 + $palPad + $palCell + $palGap + [int]($palCell / 2)
    Click $cx $cy
    $cfg = Get-Content (Join-Path $env:APPDATA "Luch\config.json") -Raw | ConvertFrom-Json
    $results += if ($cfg.color -eq "#2F86FF") {
        "T11 палитра под панелью: OK — клик по палитре сохранил #2F86FF"
    } else {
        "T11 палитра под панелью: FAIL — в конфиге $($cfg.color), палитры нет под панелью"
    }
} catch {
    $results += "T11 палитра под панелью: FAIL — $_"
}
Stop-Luch

"=== Итог ==="
$results | ForEach-Object { $_ }
