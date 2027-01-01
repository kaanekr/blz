Add-Type -AssemblyName System.Drawing

$outDir = Join-Path $PSScriptRoot '../src-tauri/target/ocr-fixtures'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$cards = @(
  @{ cx = 0.25; title = "Mücevherli Bileklik"; body = "İnfaz kritik vuruş yaparak %45 daha fazla hasar verebilir." },
  @{ cx = 0.50; title = "Tek Kişilik Dev Kadro"; body = "Işık Atışı yeteneğinin hasarı her 100 Yetenek Hızı başına %75 artar." },
  @{ cx = 0.75; title = "Abra Kadabra"; body = "20-80 Yetenek Gücü kazanırsın." }
)

foreach ($layout in @(3,4)) {
if ($layout -eq 4) {
  $cards[0].cx=0.20
  $cards[1].cx=0.40
  $cards[2].cx=0.60
  $cards+=@{cx=0.80;title="Evreka";body="Yetenek Hızı kazanırsın."}
}
foreach ($res in @(@(1280, 720), @(1920, 1080), @(2560, 1440))) {
  $w = $res[0]
  $h = $res[1]
  $bmp = New-Object System.Drawing.Bitmap($w, $h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
  $g.Clear([System.Drawing.Color]::FromArgb(255, 16, 20, 28))

  $titleFontSize = [float]($h * 0.022)
  $bodyFontSize  = [float]($h * 0.017)
  $titleFont = New-Object System.Drawing.Font("Segoe UI", $titleFontSize, [System.Drawing.FontStyle]::Bold)
  $bodyFont  = New-Object System.Drawing.Font("Segoe UI", $bodyFontSize, [System.Drawing.FontStyle]::Regular)
  $cardBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 24, 30, 42))
  $borderPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 180, 145, 70), 2)
  $textBrush = [System.Drawing.Brushes]::White
  $bodyBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 230, 235, 242))

  $sfCenter = New-Object System.Drawing.StringFormat
  $sfCenter.Alignment = [System.Drawing.StringAlignment]::Center

  foreach ($c in $cards) {
    $cardW = [int]($w * 0.19)
    $cardH = [int]($h * 0.34)
    $cardX = [int]($w * $c.cx - $cardW / 2)
    $cardY = [int]($h * 0.38)
    $g.FillRectangle($cardBrush, $cardX, $cardY, $cardW, $cardH)
    $g.DrawRectangle($borderPen, $cardX, $cardY, $cardW, $cardH)

    $titleRect = New-Object System.Drawing.RectangleF([float]($cardX + 8), [float]($h * 0.44), [float]($cardW - 16), [float]($h * 0.07))
    $g.DrawString([string]$c.title, $titleFont, $textBrush, $titleRect, $sfCenter)

    $bodyRect = New-Object System.Drawing.RectangleF([float]($cardX + 12), [float]($h * 0.515), [float]($cardW - 24), [float]($h * 0.17))
    $g.DrawString([string]$c.body, $bodyFont, $bodyBrush, $bodyRect, $sfCenter)
  }

  $rect = New-Object System.Drawing.Rectangle(0, 0, $w, $h)
  $data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $bytes = New-Object byte[] ($w * $h * 4)
  [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
  $bmp.UnlockBits($data)
  $outPath = Join-Path $outDir ("cards{0}_{1}x{2}.bgra" -f $layout, $w, $h)
  [System.IO.File]::WriteAllBytes($outPath, $bytes)
  $g.Dispose()
  $bmp.Dispose()
  Write-Host "RENDERED $outPath ($($bytes.Length) bytes)"
}
}
