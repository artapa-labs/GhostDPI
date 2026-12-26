# Draws GhostDPI's liquid-glass mark (the geometry of assets\logo.svg) with GDI+ (4x supersampled)
# and writes app\ghostdpi.ico, assets\logo-256.png and the setup's images: assets\setup-side-*.png
# (the Finished page's left panel) and assets\setup-small-*.png (the inner pages' corner). The
# outputs are committed; run this again only after changing the mark. Copyright (c) 2026 Artapa.
# MIT License (LICENSE).
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root   = Split-Path $PSScriptRoot -Parent
$assets = Join-Path $root 'assets'

$Ring = 65      # ring width outside the shield's edge, in units of the 1000-unit tile
$Gap  = 52      # dark gap between the ring and the shield

function Get-Color([string]$Hex, [int]$Alpha = 255) {
    [Drawing.Color]::FromArgb($Alpha, [Drawing.ColorTranslator]::FromHtml($Hex))
}

function Get-StopColor($Stop) {
    $a = if ($Stop.Count -ge 3) { [int]$Stop[2] } else { 255 }
    Get-Color $Stop[1] $a
}

# A linear gradient that keeps its end colours past the ends, as SVG does (GDI+ would repeat it).
function New-Gradient([float]$X1, [float]$Y1, [float]$X2, [float]$Y2, [object[]]$Stops) {
    $dx = $X2 - $X1; $dy = $Y2 - $Y1
    $p1 = New-Object Drawing.PointF(($X1 - $dx), ($Y1 - $dy))
    $p2 = New-Object Drawing.PointF(($X2 + $dx), ($Y2 + $dy))
    $first = Get-StopColor $Stops[0]; $last = Get-StopColor $Stops[-1]
    $brush = New-Object Drawing.Drawing2D.LinearGradientBrush($p1, $p2, $first, $last)
    $colors = @($first); $pos = @([float]0)
    foreach ($s in $Stops) { $colors += Get-StopColor $s; $pos += [float](($s[0] + 1) / 3) }
    $colors += $last; $pos += [float]1
    $blend = New-Object Drawing.Drawing2D.ColorBlend($colors.Count)
    $blend.Colors = $colors; $blend.Positions = $pos
    $brush.InterpolationColors = $blend
    return $brush
}

function New-RoundRect([float]$X, [float]$Y, [float]$W, [float]$H, [float]$R) {
    $p = New-Object Drawing.Drawing2D.GraphicsPath
    $d = 2 * $R
    $p.AddArc($X, $Y, $d, $d, 180, 90); $p.AddArc($X + $W - $d, $Y, $d, $d, 270, 90)
    $p.AddArc($X + $W - $d, $Y + $H - $d, $d, $d, 0, 90); $p.AddArc($X, $Y + $H - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    return $p
}

function New-Shield {
    $p = New-Object Drawing.Drawing2D.GraphicsPath
    $p.AddBezier(500, 205, 592, 244, 680, 268, 748, 282)
    $p.AddLine(748, 282, 748, 492)
    $p.AddBezier(748, 492, 748, 644, 644, 748, 500, 808)
    $p.AddBezier(500, 808, 356, 748, 252, 644, 252, 492)
    $p.AddLine(252, 492, 252, 282)
    $p.AddBezier(252, 282, 320, 268, 408, 244, 500, 205)
    $p.CloseFigure()
    return $p
}

# The liquid-glass tile, backlight, dual-corner specular bezel, emerald ring, obsidian gap,
# shield and split-packet bars, Size pixels wide, at the current origin.
function Draw-Mark([Drawing.Graphics]$G, [float]$Size, [int]$TargetPx = 256) {
    $state = $G.Save()
    $G.ScaleTransform($Size / 1000, $Size / 1000)

    $tileRect = New-RoundRect 16 16 968 968 228
    $tileBrush = New-Gradient 160 60 840 940 @(@(0, '#222d28'), @(0.50, '#0d1210'), @(1, '#050706'))
    $G.FillPath($tileBrush, $tileRect)

    $G.SetClip($tileRect)
    # Curved top-left liquid-glass dome highlight (unmistakably glossy even at 32-48px)
    $domePath = New-Object Drawing.Drawing2D.GraphicsPath
    $domePath.AddLine(0, 0, 1000, 0)
    $domePath.AddLine(1000, 0, 1000, 470)
    $domePath.AddBezier(1000, 470, 680, 310, 320, 340, 0, 560)
    $domePath.CloseFigure()
    $domeBrush = New-Gradient 140 20 620 520 @(@(0, '#ffffff', 68), @(0.42, '#ffffff', 20), @(1, '#ffffff', 0))
    $G.FillPath($domeBrush, $domePath)

    # Smooth bottom-right emerald glass caustic refraction (linear gradient -> zero ellipse rim)
    $causticBrush = New-Gradient 980 980 480 480 @(@(0, '#34d399', 62), @(0.42, '#10b981', 18), @(1, '#10b981', 0))
    $G.FillPath($causticBrush, $tileRect)

    # Smooth centered emerald backlight behind shield (smooth Gaussian-style stops -> zero hard ring)
    $glowPath = New-Object Drawing.Drawing2D.GraphicsPath
    $glowPath.AddEllipse(-60, -50, 1120, 1120)
    $pgb = New-Object Drawing.Drawing2D.PathGradientBrush($glowPath)
    $pgb.CenterPoint = New-Object Drawing.PointF(500, 510)
    $glowBlend = New-Object Drawing.Drawing2D.ColorBlend(4)
    $glowBlend.Positions = @([float]0.0, [float]0.38, [float]0.72, [float]1.0)
    $glowBlend.Colors = @(
        (Get-Color '#10b981' 0),
        (Get-Color '#10b981' 12),
        (Get-Color '#34d399' 44),
        (Get-Color '#34d399' 84)
    )
    $pgb.InterpolationColors = $glowBlend
    $G.FillPath($pgb, $glowPath)
    $G.ResetClip()

    # Optical tuning at small taskbar/titlebar icon sizes keeps the liquid-glass bezel unmistakable.
    $bevelWidth = if ($TargetPx -le 24) { 44 } elseif ($TargetPx -le 48) { 36 } else { 24 }
    $bevelInset = 16 + ($bevelWidth / 2)
    $bevelRect  = New-RoundRect $bevelInset $bevelInset (1000 - 2 * $bevelInset) (1000 - 2 * $bevelInset) (228 - ($bevelWidth / 2))
    $bevelBrush = New-Gradient 80 80 920 920 @(
        @(0,    '#ffffff', 245),
        @(0.22, '#a7f3d0', 148),
        @(0.50, '#ffffff', 46),
        @(0.78, '#34d399', 172),
        @(1,    '#10b981', 240)
    )
    $bevelPen = New-Object Drawing.Pen($bevelBrush, $bevelWidth)
    $G.DrawPath($bevelPen, $bevelRect)

    $innerScale = if ($TargetPx -le 24) { 0.94 } else { 0.90 }
    $G.TranslateTransform(500, 500)
    $G.ScaleTransform($innerScale, $innerScale)
    $G.TranslateTransform(-500, -500)

    $shield = New-Shield
    $ringBrush = New-Gradient 200 160 800 840 @(@(0, '#6ee7b7'), @(0.38, '#34d399'), @(0.72, '#10b981'), @(1, '#0d9488'))
    $ringPen = New-Object Drawing.Pen($ringBrush, (2 * ($Ring + $Gap))); $ringPen.LineJoin = 'Round'
    $G.FillPath($ringBrush, $shield); $G.DrawPath($ringPen, $shield)

    $gapBrush = New-Object Drawing.SolidBrush (Get-Color '#0b110e')
    $gapPen = New-Object Drawing.Pen((Get-Color '#0b110e'), (2 * $Gap)); $gapPen.LineJoin = 'Round'
    $G.FillPath($gapBrush, $shield); $G.DrawPath($gapPen, $shield)

    $bodyBrush = New-Gradient 500 205 500 808 @(@(0, '#ffffff'), @(0.55, '#e6fff5'), @(1, '#a7f3d0'))
    $G.FillPath($bodyBrush, $shield)

    $barBrush = New-Object Drawing.SolidBrush (Get-Color '#0a130f')
    foreach ($b in @(@(352, 424, 116), @(514, 424, 134), @(352, 514, 176), @(574, 514, 74))) {
        $G.FillPath($barBrush, (New-RoundRect $b[0] $b[1] $b[2] 46 23))
    }
    $G.Restore($state)
}

function New-Canvas([int]$W, [int]$H) {
    $bmp = New-Object Drawing.Bitmap($W, $H, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
    $g.CompositingQuality = 'HighQuality'; $g.InterpolationMode = 'HighQualityBicubic'
    $g.TextRenderingHint = 'AntiAliasGridFit'
    return $bmp, $g
}

function Get-MarkBitmap([int]$Size, [float]$Inset = 0) {
    $ss = [Math]::Max(4, [int][Math]::Ceiling(256 / [Math]::Max(1, $Size)))
    $ss = [Math]::Min($ss, 8)
    $hiSize = $Size * $ss
    $hiBmp, $hiG = New-Canvas $hiSize $hiSize
    $hiG.TranslateTransform($hiSize * $Inset, $hiSize * $Inset)
    Draw-Mark $hiG ($hiSize * (1 - 2 * $Inset)) $Size
    $hiG.Dispose()

    $bmp, $g = New-Canvas $Size $Size
    $g.DrawImage($hiBmp, (New-Object Drawing.Rectangle(0, 0, $Size, $Size)))
    $g.Dispose()
    $hiBmp.Dispose()
    return $bmp
}

function Get-PngBytes([Drawing.Bitmap]$Bmp) {
    $ms = New-Object IO.MemoryStream
    $Bmp.Save($ms, [Drawing.Imaging.ImageFormat]::Png)
    return , $ms.ToArray()
}

# A 32-bit DIB with its AND mask, as icon files store every image below 256 px (.NET's Icon cannot
# turn a smaller PNG image back into a bitmap).
function Get-DibBytes([Drawing.Bitmap]$Bmp) {
    $w = $Bmp.Width; $h = $Bmp.Height
    $data = $Bmp.LockBits((New-Object Drawing.Rectangle(0, 0, $w, $h)), 'ReadOnly', 'Format32bppArgb')
    $px = New-Object byte[] ($data.Stride * $h)
    [Runtime.InteropServices.Marshal]::Copy($data.Scan0, $px, 0, $px.Length)
    $stride = $data.Stride
    $Bmp.UnlockBits($data)
    $maskStride = [int][Math]::Floor(($w + 31) / 32) * 4
    $ms = New-Object IO.MemoryStream
    $bw = New-Object IO.BinaryWriter($ms)
    foreach ($v in 40, $w, (2 * $h)) { $bw.Write([int]$v) }
    $bw.Write([int16]1); $bw.Write([int16]32)
    foreach ($v in 0, ($w * $h * 4 + $maskStride * $h), 0, 0, 0, 0) { $bw.Write([int]$v) }
    for ($y = $h - 1; $y -ge 0; $y--) { $bw.Write($px, $y * $stride, $w * 4) }
    for ($y = $h - 1; $y -ge 0; $y--) {
        $row = New-Object byte[] $maskStride
        for ($x = 0; $x -lt $w; $x++) {
            if ($px[$y * $stride + $x * 4 + 3] -eq 0) { $row[[int][Math]::Floor($x / 8)] = $row[[int][Math]::Floor($x / 8)] -bor (0x80 -shr ($x % 8)) }
        }
        $bw.Write($row)
    }
    $bw.Flush()
    return , $ms.ToArray()
}

function Save-Icon([string]$Path, [int[]]$Sizes) {
    $images = foreach ($s in $Sizes) {
        $bmp = Get-MarkBitmap $s
        , $(if ($s -ge 256) { Get-PngBytes $bmp } else { Get-DibBytes $bmp })
        $bmp.Dispose()
    }
    $fs = [IO.File]::Create($Path)
    $bw = New-Object IO.BinaryWriter($fs)
    $bw.Write([int16]0); $bw.Write([int16]1); $bw.Write([int16]$Sizes.Count)
    $offset = 6 + 16 * $Sizes.Count
    for ($i = 0; $i -lt $Sizes.Count; $i++) {
        $s = $Sizes[$i]; $len = $images[$i].Length
        $bw.Write([byte]($s % 256)); $bw.Write([byte]($s % 256)); $bw.Write([byte]0); $bw.Write([byte]0)
        $bw.Write([int16]1); $bw.Write([int16]32); $bw.Write([int]$len); $bw.Write([int]$offset)
        $offset += $len
    }
    foreach ($img in $images) { $bw.Write($img) }
    $bw.Close()
}

# The Finished page's left panel: the liquid-glass mark over an IGN-dithered Gaussian emerald/teal
# bloom on a pure obsidian ground (zero 8-bit banding or radial clip edges), the name below.
function Save-SideImage([int]$W, [int]$H, [string]$Path) {
    $bmp = New-Object Drawing.Bitmap($W, $H, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $cx = $W * 0.5; $cy = $H * 0.36
    $sigmaX = $W * 0.52; $sigmaY = $H * 0.25
    $inv2Sx = 1.0 / (2.0 * $sigmaX * $sigmaX); $inv2Sy = 1.0 / (2.0 * $sigmaY * $sigmaY)
    $data = $bmp.LockBits((New-Object Drawing.Rectangle(0, 0, $W, $H)), 'WriteOnly', 'Format32bppArgb')
    $px = New-Object byte[] ($data.Stride * $H)
    $stride = $data.Stride
    for ($y = 0; $y -lt $H; $y++) {
        $dy = $y - $cy
        $dy2 = $dy * $dy * $inv2Sy
        $yFade = 1.0 - ($y / [double]$H)
        $rowOff = $y * $stride
        for ($x = 0; $x -lt $W; $x++) {
            $dx = $x - $cx
            $g0 = [Math]::Exp(-($dx * $dx * $inv2Sx + $dy2))
            $ign = (52.9829189 * ((0.06711056 * $x + 0.00583715 * $y) % 1.0)) % 1.0
            $d = $ign - 0.5
            $r = 6.0 + 3.0 * $yFade + 11.0 * $g0 + $d
            $g = 6.0 + 6.0 * $yFade + 54.0 * $g0 + $d
            $b = 6.0 + 4.5 * $yFade + 38.0 * $g0 + $d
            $i = $rowOff + $x * 4
            $px[$i]     = [byte][Math]::Min(255, [Math]::Max(0, [Math]::Round($b)))
            $px[$i + 1] = [byte][Math]::Min(255, [Math]::Max(0, [Math]::Round($g)))
            $px[$i + 2] = [byte][Math]::Min(255, [Math]::Max(0, [Math]::Round($r)))
            $px[$i + 3] = 255
        }
    }
    [Runtime.InteropServices.Marshal]::Copy($px, 0, $data.Scan0, $px.Length)
    $bmp.UnlockBits($data)

    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
    $g.CompositingQuality = 'HighQuality'; $g.InterpolationMode = 'HighQualityBicubic'
    $g.TextRenderingHint = 'AntiAliasGridFit'
    $size = [int][Math]::Round($W * 0.52)
    $markBmp = Get-MarkBitmap $size
    $g.DrawImage($markBmp, [int][Math]::Round($cx - $size / 2), [int][Math]::Round($cy - $size / 2), $size, $size)
    $markBmp.Dispose()
    $font = New-Object Drawing.Font('Segoe UI Semibold', ($W * 0.105), [Drawing.FontStyle]::Regular, [Drawing.GraphicsUnit]::Pixel)
    $fmt = New-Object Drawing.StringFormat
    $fmt.Alignment = 'Center'
    $g.DrawString('GhostDPI', $font, (New-Object Drawing.SolidBrush (Get-Color '#f5f5f5')),
        (New-Object Drawing.RectangleF(0, ($cy + $size / 2 + $W * 0.09), $W, ($W * 0.2))), $fmt)
    $subFont = New-Object Drawing.Font('Segoe UI', ($W * 0.055), [Drawing.FontStyle]::Regular, [Drawing.GraphicsUnit]::Pixel)
    $g.DrawString('by Artapa', $subFont, (New-Object Drawing.SolidBrush (Get-Color '#8E9994')),
        (New-Object Drawing.RectangleF(0, ($cy + $size / 2 + $W * 0.22), $W, ($W * 0.12))), $fmt)
    $g.Dispose()
    $bmp.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

Save-Icon (Join-Path $root 'app\ghostdpi.ico') @(16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
$logo = Get-MarkBitmap 256
$logo.Save((Join-Path $assets 'logo-256.png'), [Drawing.Imaging.ImageFormat]::Png)
$logo.Dispose()
# Inno Setup 7 picks the image that best fits the area at the current DPI (100%, 150%, 200%, 250%).
foreach ($size in @(@(202, 386), @(336, 643), @(430, 824), @(534, 1022))) {
    Save-SideImage $size[0] $size[1] (Join-Path $assets "setup-side-$($size[0]).png")
}
foreach ($s in 58, 77, 97, 116, 159) {
    $bmp = Get-MarkBitmap $s 0.04
    $bmp.Save((Join-Path $assets "setup-small-$s.png"), [Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
Get-ChildItem -LiteralPath $assets -File | ForEach-Object { '{0,-24} {1,8:N0} bytes' -f $_.Name, $_.Length }
'{0,-24} {1,8:N0} bytes' -f 'app\ghostdpi.ico', (Get-Item -LiteralPath (Join-Path $root 'app\ghostdpi.ico')).Length
