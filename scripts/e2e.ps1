# Luch end-to-end check: mouse/keyboard emulation + screenshots.
# Run: pwsh -File scripts\e2e.ps1
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$exe = Join-Path $root "target\debug\luch.exe"
$log = Join-Path $env:LOCALAPPDATA "Luch\luch.log"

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
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
  static extern int SHGetKnownFolderPath(ref Guid id, uint flags, IntPtr token, out IntPtr path);
  public static string DownloadsFolder() {
    var id = new Guid("374DE290-123F-4565-9164-39C4925E467B");
    IntPtr p = IntPtr.Zero;
    try {
      SHGetKnownFolderPath(ref id, 0, IntPtr.Zero, out p);
      return Marshal.PtrToStringUni(p);
    } finally {
      if (p != IntPtr.Zero) Marshal.FreeCoTaskMem(p);
    }
  }
}
"@

# Where Luch saves PNGs: save_dir from the config when set, else the system Downloads folder
function Get-DownloadsDir {
    $cfgPath = Join-Path $env:APPDATA "Luch\config.json"
    $cfg = $null
    if (Test-Path $cfgPath) { $cfg = Get-Content $cfgPath -Raw | ConvertFrom-Json }
    if ($cfg -and $cfg.save_dir -and $cfg.save_dir.Trim()) {
        return [Environment]::ExpandEnvironmentVariables($cfg.save_dir.Trim())
    }
    return [LuchInput]::DownloadsFolder()
}

# UI geometry: the layout's logical pixels * screen scale
$scale = [LuchInput]::GetDpiForSystem() / 96.0
function Px([double]$v) { [int][math]::Round($v * $scale) }
$uiPad = Px 6
$uiBtn = Px 26
$uiGap = Px 8
$uiSwatch = Px 18
$uiPanelW = $uiPad * 2 + $uiBtn * 10 + $uiSwatch + $uiGap * 10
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

# Opens the next capture in the running Luch process, as the tray icon and PrtScn do.
function Request-Capture {
    $h = [LuchInput]::FindWindow("LuchMain", [NullString]::Value)
    if ($h -eq [IntPtr]::Zero) { throw "окно LuchMain не найдено" }
    $before = (Get-Content $log -ErrorAction SilentlyContinue | Measure-Object).Count
    # WM_APP_CAPTURE = WM_APP + 1
    [LuchInput]::PostMessage($h, 0x8001, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    if (-not (Wait-Log -Pattern "оверлей открыт" -FromIndex $before)) {
        throw "оверлей не открылся за 6 с"
    }
    Start-Sleep -Milliseconds 250
}

# A borderless topmost window of a solid color at screen pixels (x, y, w, h): a known
# background for pixel checks. The overlay covers it while a capture is open.
function Show-Block {
    param([int]$X, [int]$Y, [int]$W, [int]$H, [string]$Hex)
    $f = New-Object System.Windows.Forms.Form
    $f.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
    $f.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
    # the script is DPI-unaware: place it in logical pixels
    $f.Location = New-Object System.Drawing.Point([int][math]::Round($X / $scale), [int][math]::Round($Y / $scale))
    $f.Size = New-Object System.Drawing.Size([int][math]::Round($W / $scale), [int][math]::Round($H / $scale))
    $f.BackColor = [System.Drawing.ColorTranslator]::FromHtml($Hex)
    $f.ShowInTaskbar = $false
    $f.TopMost = $true
    $f.Show()
    $f.Refresh()
    [System.Windows.Forms.Application]::DoEvents()
    return $f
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

# RRGGBB of a pixel of the clipboard image
function Clipboard-Pixel {
    param([int]$x, [int]$y)
    $cmd = "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; " +
        "`$i=[System.Windows.Forms.Clipboard]::GetImage(); " +
        "if (`$i) { `$c=([System.Drawing.Bitmap]`$i).GetPixel($x, $y); '{0:X2}{1:X2}{2:X2}' -f `$c.R, `$c.G, `$c.B } else { 'none' }"
    ((& powershell.exe -NoProfile -STA -Command $cmd) | Out-String).Trim()
}

function Press-Ctrl {
    param([byte]$vk)
    [LuchInput]::keybd_event(0x11, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [LuchInput]::keybd_event($vk, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [LuchInput]::keybd_event($vk, 0, 2, [IntPtr]::Zero)
    [LuchInput]::keybd_event(0x11, 0, 2, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 400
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
    Start-Luch
    # the config is read after the start: Luch may have brought it to the current format
    $downloads = Get-DownloadsDir
    $before = @(Get-ChildItem $downloads -Filter "luch_*.png" -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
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
    $swatchX = $panelX + $uiPad + 6 * ($uiBtn + $uiGap) + [int]($uiSwatch / 2)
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
    $swatchCx = $panelX + $uiPad + 6 * ($uiBtn + $uiGap) + [int][math]::Floor($uiSwatch / 2)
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

# --- T12: resize by a corner and an edge -> clipboard ---------------------------------
try {
    Start-Luch
    Drag $sx1 $sy1 $sx2 $sy2
    # the bottom right corner out by 100 x 60, then the left edge in by 40
    Drag $sx2 $sy2 ($sx2 + 100) ($sy2 + 60)
    $midY = [int](($sy1 + $sy2) / 2)
    Drag $sx1 $midY ($sx1 + 40) $midY
    Shot (Join-Path $root "overlay-resized.png")
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $size = (Clipboard-ImageSize).Trim()
    $want = "$($sx2 + 100 - $sx1 - 40)x$($sy2 + 60 - $sy1)"
    $results += if ($size -eq $want) {
        "T12 ресайз: OK — в буфере $size"
    } else {
        "T12 ресайз: FAIL — в буфере '$size', ждали $want"
    }
} catch {
    $results += "T12 ресайз: FAIL — $_"
}
Stop-Luch

# --- T14: arrow -> clipboard, Ctrl+Z takes it back -------------------------------------
# The arrow from (60, 60) to (300, 200) inside the selection: the middle of its shaft
# must have the chosen color in the copied picture, and must not after Ctrl+Z.
function Draw-Arrow {
    Drag $sx1 $sy1 $sx2 $sy2
    $panelX = $sx2 - $uiPanelW
    $panelY = $sy2 + (Px 6)
    Click ($panelX + $uiPad + [int]($uiBtn / 2)) ($panelY + [int]($uiPanelH / 2))
    Drag ($sx1 + 60) ($sy1 + 60) ($sx1 + 300) ($sy1 + 200)
}
try {
    $cfg = Get-Content (Join-Path $env:APPDATA "Luch\config.json") -Raw | ConvertFrom-Json
    $want = $cfg.color.TrimStart("#").ToUpper()
    Start-Luch
    Draw-Arrow
    Shot (Join-Path $root "overlay-arrow.png")
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $px = Clipboard-Pixel 180 130
    $results += if ($px -eq $want) {
        "T14 стрелка: OK — в буфере стрелка цвета #$px"
    } else {
        "T14 стрелка: FAIL — в середине стрелки #$px, ждали #$want"
    }
    Stop-Luch

    Start-Luch
    Draw-Arrow
    Press-Ctrl 0x5A
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $px = Clipboard-Pixel 180 130
    $results += if ($px -ne $want -and $px -ne "none") {
        "T14 Ctrl+Z: OK — стрелки в буфере нет"
    } else {
        "T14 Ctrl+Z: FAIL — пиксель #$px"
    }
} catch {
    $results += "T14 стрелка: FAIL — $_"
}
Stop-Luch

# --- T15: pen, rectangle and text -> clipboard -----------------------------------------
# Pixels near the chosen color in an area of the clipboard image (text is antialiased).
function Clipboard-ColorCount {
    param([int]$x0, [int]$y0, [int]$x1, [int]$y1, [string]$Hex)
    $cmd = "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; " +
        "`$i=[System.Windows.Forms.Clipboard]::GetImage(); if (-not `$i) { 'none'; exit }; " +
        "`$b=[System.Drawing.Bitmap]`$i; `$w=[Convert]::ToInt32('$Hex',16); " +
        "`$r=(`$w -shr 16) -band 255; `$g=(`$w -shr 8) -band 255; `$bl=`$w -band 255; `$n=0; " +
        "for (`$y=$y0; `$y -lt $y1; `$y++) { for (`$x=$x0; `$x -lt $x1; `$x++) { " +
        "`$c=`$b.GetPixel(`$x,`$y); if ([math]::Abs(`$c.R-`$r)+[math]::Abs(`$c.G-`$g)+[math]::Abs(`$c.B-`$bl) -lt 60) { `$n++ } } }; `$n"
    ((& powershell.exe -NoProfile -STA -Command $cmd) | Out-String).Trim()
}
# The center of the panel button `$Index` under the selection (0 arrow, 1 pen, 2 rectangle,
# 3 steps, 4 mosaic, 5 text).
function Button-Center {
    param([int]$Index)
    $panelX = $sx2 - $uiPanelW
    $panelY = $sy2 + (Px 6)
    @(($panelX + $uiPad + $Index * ($uiBtn + $uiGap) + [int]($uiBtn / 2)), ($panelY + [int]($uiPanelH / 2)))
}
# Selects the area and picks the panel button `$Index`.
function Pick-Tool {
    param([int]$Index)
    Drag $sx1 $sy1 $sx2 $sy2
    $c = Button-Center $Index
    Click $c[0] $c[1]
}
try {
    $cfg = Get-Content (Join-Path $env:APPDATA "Luch\config.json") -Raw | ConvertFrom-Json
    $want = $cfg.color.TrimStart("#").ToUpper()

    # pen: a horizontal stroke at y = 100
    Start-Luch
    Pick-Tool 1
    Drag ($sx1 + 60) ($sy1 + 100) ($sx1 + 300) ($sy1 + 100)
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $px = Clipboard-Pixel 180 100
    $results += if ($px -eq $want) { "T15 карандаш: OK — #$px" } else { "T15 карандаш: FAIL — #$px, ждали #$want" }
    Stop-Luch

    # rectangle (any outline from tools.shape): its left side crosses (60, 130)
    Start-Luch
    Pick-Tool 2
    Drag ($sx1 + 60) ($sy1 + 60) ($sx1 + 300) ($sy1 + 200)
    Shot (Join-Path $root "overlay-rect.png")
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $px = Clipboard-Pixel 60 130
    $results += if ($px -eq $want) { "T15 прямоугольник: OK — #$px" } else { "T15 прямоугольник: FAIL — #$px, ждали #$want" }
    Stop-Luch

    # text: "WWW", Enter is a new line (no copy), "W", Esc ends typing, Enter copies
    Start-Luch
    Pick-Tool 5
    Click ($sx1 + 100) ($sy1 + 100)
    Press 0x57; Press 0x57; Press 0x57
    Press 0x0D
    Press 0x57
    Shot (Join-Path $root "overlay-text.png")
    Press 0x1B
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $line1 = Clipboard-ColorCount 95 85 200 115 $want
    $line2 = Clipboard-ColorCount 95 115 140 145 $want
    $results += if ([int]$line1 -gt 15 -and [int]$line2 -gt 5) {
        "T15 текст: OK — две строки ($line1 и $line2 px цвета)"
    } else {
        "T15 текст: FAIL — пикселей цвета: $line1 и $line2"
    }
} catch {
    $results += "T15 инструменты: FAIL — $_"
}
Stop-Luch

# --- T16: arrow options by a right click: a thick line -> clipboard ---------------------
# The popover hangs over the arrow button, 8 px above the panel; Esc closes it and keeps
# the capture. The thick line from (60, 60) to (300, 200) covers a pixel 1 px off its
# axis (a thin one does not), and has no head beside its end.
function RightClick {
    param([int]$x, [int]$y)
    [LuchInput]::SetCursorPos($x, $y) | Out-Null
    Start-Sleep -Milliseconds 150
    [LuchInput]::mouse_event(0x0008, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [LuchInput]::mouse_event(0x0010, 0, 0, 0, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 350
}
$cfgPath = Join-Path $env:APPDATA "Luch\config.json"
$cfgText = Get-Content $cfgPath -Raw -Encoding UTF8
try {
    $want = ($cfgText | ConvertFrom-Json).color.TrimStart("#").ToUpper()
    Start-Luch
    Drag $sx1 $sy1 $sx2 $sy2
    $panelX = $sx2 - $uiPanelW
    $panelY = $sy2 + (Px 6)
    $arrowX = $panelX + $uiPad + [int]($uiBtn / 2)
    $optW = $uiPad * 2 + $uiBtn * 4 + (Px 6) * 3
    $optX = $arrowX - [int][math]::Floor($optW / 2)
    $optY = $panelY - (Px 8) - $uiPanelH
    $before = (Get-Content $log | Measure-Object).Count
    RightClick $arrowX ($panelY + [int]($uiPanelH / 2))
    Shot (Join-Path $root "overlay-options.png")
    Press 0x1B
    $cancelled = Wait-Log -Pattern "захват отменён" -FromIndex $before -TimeoutMs 800
    $results += if (-not $cancelled) { "T16 поповер: OK — Esc закрыл его, захват жив" } else { "T16 поповер: FAIL — Esc отменил захват" }

    # the fourth variant: a thick line
    RightClick $arrowX ($panelY + [int]($uiPanelH / 2))
    Click ($optX + $uiPad + 3 * ($uiBtn + (Px 6)) + [int]($uiBtn / 2)) ($optY + [int]($uiPanelH / 2))
    $cfg = Get-Content $cfgPath -Raw | ConvertFrom-Json
    $results += if (-not $cfg.tools.arrow_head -and $cfg.tools.arrow_width -eq 4) {
        "T16 вариант: OK — в конфиге линия толщиной 4"
    } else {
        "T16 вариант: FAIL — arrow_head=$($cfg.tools.arrow_head), arrow_width=$($cfg.tools.arrow_width)"
    }
    Drag ($sx1 + 60) ($sy1 + 60) ($sx1 + 300) ($sy1 + 200)
    Shot (Join-Path $root "overlay-line.png")
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $off = Clipboard-Pixel 180 (130 + (Px 1))
    # where an arrow's head would spread: 16 px back from the end, 6 px aside
    $len = [math]::Sqrt(240 * 240 + 140 * 140)
    $ux = 240 / $len; $uy = 140 / $len
    $hx = [int][math]::Floor(300.5 - $ux * $scale * 16 - $uy * $scale * 6)
    $hy = [int][math]::Floor(200.5 - $uy * $scale * 16 + $ux * $scale * 6)
    $head = Clipboard-Pixel $hx $hy
    $results += if ($off -eq $want -and $head -ne $want -and $head -ne "none") {
        "T16 толстая линия: OK — толщина есть, наконечника нет"
    } else {
        "T16 толстая линия: FAIL — сбоку от оси #$off, у конца #$head, ждали #$want и не его"
    }

    # the rectangle's popover (three variants): the third one is the ellipse
    Start-Luch
    Drag $sx1 $sy1 $sx2 $sy2
    $rectX = $panelX + $uiPad + 2 * ($uiBtn + $uiGap) + [int]($uiBtn / 2)
    RightClick $rectX ($panelY + [int]($uiPanelH / 2))
    $opt3X = $rectX - [int][math]::Floor(($uiPad * 2 + $uiBtn * 3 + (Px 6) * 2) / 2)
    Click ($opt3X + $uiPad + 2 * ($uiBtn + (Px 6)) + [int]($uiBtn / 2)) ($optY + [int]($uiPanelH / 2))
    $cfg = Get-Content $cfgPath -Raw | ConvertFrom-Json
    $results += if ($cfg.tools.shape -eq "ellipse") {
        "T16 форма прямоугольника: OK — эллипс"
    } else {
        "T16 форма прямоугольника: FAIL — shape=$($cfg.tools.shape)"
    }
} catch {
    $results += "T16 вариации инструментов: FAIL — $_"
}
Stop-Luch
[System.IO.File]::WriteAllText($cfgPath, $cfgText)

# --- T17: steps and mosaic -> clipboard ----------------------------------------------
# Two clicks put circles 1 and 2 in the chosen color; a right click on the steps button
# opens its options and keeps the capture, Esc closes them. A mosaic over a typed "WWW"
# covers it with blocks of the screen under it: the text color is gone.
try {
    $want = ($cfgText | ConvertFrom-Json).color.TrimStart("#").ToUpper()
    Start-Luch
    Pick-Tool 3
    $c = Button-Center 3
    $before = (Get-Content $log | Measure-Object).Count
    RightClick $c[0] $c[1]
    $cancelled = Wait-Log -Pattern "захват отменён" -FromIndex $before -TimeoutMs 800
    Press 0x1B
    Click ($sx1 + 100) ($sy1 + 100)
    Click ($sx1 + 200) ($sy1 + 100)
    Shot (Join-Path $root "overlay-steps.png")
    Press 0x0D
    Start-Sleep -Milliseconds 500
    # left of the center, clear of the number
    $p1 = Clipboard-Pixel (100 - (Px 9)) 100
    $p2 = Clipboard-Pixel (200 - (Px 9)) 100
    $results += if ($cancelled) {
        "T17 шаги: FAIL — правый клик по кнопке отменил захват"
    } elseif ($p1 -eq $want -and $p2 -eq $want) {
        "T17 шаги: OK — два круга #$p1"
    } else {
        "T17 шаги: FAIL — #$p1 и #$p2, ждали #$want"
    }
    Stop-Luch

    Start-Luch
    Pick-Tool 5
    Click ($sx1 + 100) ($sy1 + 100)
    Press 0x57; Press 0x57; Press 0x57
    Press 0x1B
    $c = Button-Center 4
    Click $c[0] $c[1]
    Drag ($sx1 + 80) ($sy1 + 70) ($sx1 + 260) ($sy1 + 130)
    Shot (Join-Path $root "overlay-mosaic.png")
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $left = Clipboard-ColorCount 95 85 200 115 $want
    $results += if ([int]$left -lt 5) {
        "T17 мозаика: OK — текста под ней не видно ($left px цвета)"
    } else {
        "T17 мозаика: FAIL — пикселей цвета текста: $left"
    }
} catch {
    $results += "T17 шаги и мозаика: FAIL — $_"
}
Stop-Luch

# --- T18: the text being typed is dragged -> clipboard ---------------------------------
# "WWW" typed at y = 100 and dragged 100 px down: its color leaves the old place and
# shows at the new one.
try {
    $want = ($cfgText | ConvertFrom-Json).color.TrimStart("#").ToUpper()
    Start-Luch
    Pick-Tool 5
    Click ($sx1 + 100) ($sy1 + 100)
    Press 0x57; Press 0x57; Press 0x57
    Drag ($sx1 + 110) ($sy1 + 100) ($sx1 + 110) ($sy1 + 200)
    Shot (Join-Path $root "overlay-text-moved.png")
    Press 0x1B
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $old = Clipboard-ColorCount 95 85 200 115 $want
    $new = Clipboard-ColorCount 95 185 200 215 $want
    $results += if ([int]$old -lt 5 -and [int]$new -gt 20) {
        "T18 перенос текста: OK — $new px цвета на новом месте"
    } else {
        "T18 перенос текста: FAIL — на старом месте $old px, на новом $new px"
    }
} catch {
    $results += "T18 перенос текста: FAIL — $_"
}
Stop-Luch
[System.IO.File]::WriteAllText($cfgPath, $cfgText)

# --- T19: a new capture starts without a tool -------------------------------------------
# The arrow drawn in capture 1 is not carried into capture 2 opened in the same process:
# it has no tool on, so a drag inside the selection moves it by 60 x 40 instead of
# drawing. On a cyan field with a magenta marker, the moved picture shows the marker at
# its top left (20, 20) and cyan where an arrow's midpoint would be (90, 80).
try {
    $bg = Show-Block $sx1 $sy1 ($sx2 - $sx1 + 60) ($sy2 - $sy1 + 40) "#00C8FF"
    $mark = Show-Block ($sx1 + 70) ($sy1 + 50) 30 30 "#FF00FF"
    $mark.BringToFront()
    [System.Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 300
    Start-Luch
    Pick-Tool 0
    Drag ($sx1 + 60) ($sy1 + 60) ($sx1 + 130) ($sy1 + 100)
    Press 0x1B
    $cfg = Get-Content $cfgPath -Raw | ConvertFrom-Json
    $carried = $cfg.tools.PSObject.Properties.Name -contains "tool"
    & powershell.exe -NoProfile -STA -Command "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Clipboard]::Clear()" | Out-Null
    Request-Capture
    Drag $sx1 $sy1 $sx2 $sy2
    Drag ($sx1 + 60) ($sy1 + 60) ($sx1 + 120) ($sy1 + 100)
    Press 0x0D
    Start-Sleep -Milliseconds 500
    $size = (Clipboard-ImageSize).Trim()
    $corner = Clipboard-Pixel 20 20
    $mid = Clipboard-Pixel 90 80
    $results += if (-not $carried -and $size -eq "$($sx2 - $sx1)x$($sy2 - $sy1)" -and $corner -eq "FF00FF" -and $mid -eq "00C8FF") {
        "T19 без инструмента: OK — новый захват двигает выделение ($size), стрелки нет"
    } else {
        "T19 без инструмента: FAIL — ключ tool: $carried, размер '$size', угол #$corner (ждали FF00FF), середина #$mid (ждали 00C8FF)"
    }
} catch {
    $results += "T19 без инструмента: FAIL — $_"
} finally {
    foreach ($f in @($mark, $bg)) {
        if ($f) { $f.Close(); $f.Dispose() }
    }
}
Stop-Luch
[System.IO.File]::WriteAllText($cfgPath, $cfgText)

# --- T13: beam off in the config (shot for a visual check) -----------------------------
$cfgPath = Join-Path $env:APPDATA "Luch\config.json"
$cfgText = Get-Content $cfgPath -Raw -Encoding UTF8
try {
    $cfg = $cfgText | ConvertFrom-Json
    $cfg | Add-Member -NotePropertyName beam -NotePropertyValue $false -Force
    [System.IO.File]::WriteAllText($cfgPath, ($cfg | ConvertTo-Json -Depth 5))
    Start-Luch
    Drag $sx1 $sy1 $sx2 $sy2
    Shot (Join-Path $root "overlay-no-beam.png")
    $results += "T13 без луча: снимок overlay-no-beam.png, луча быть не должно"
} catch {
    $results += "T13 без луча: FAIL — $_"
}
Stop-Luch
[System.IO.File]::WriteAllText($cfgPath, $cfgText)

"=== Итог ==="
$results | ForEach-Object { $_ }
