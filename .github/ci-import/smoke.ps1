param([string]$Exe)
$ErrorActionPreference = 'Stop'
$r = Join-Path (Get-Location) 'smoke'; $card = "$r\vol\CARD\DCIM\100CANON"
New-Item -ItemType Directory -Force $card | Out-Null
Add-Type -AssemblyName System.Drawing
1..6 | ForEach-Object {
  $b = New-Object System.Drawing.Bitmap 1500, 1000
  $g = [System.Drawing.Graphics]::FromImage($b)
  $g.Clear([System.Drawing.Color]::FromArgb(40 * $_, 90, 220 - 30 * $_))
  $g.FillEllipse([System.Drawing.Brushes]::Khaki, 200 * $_, 300, 300, 300)
  $b.Save("$card\IMG_000$_.JPG", [System.Drawing.Imaging.ImageFormat]::Jpeg); $g.Dispose(); $b.Dispose()
}
$n = 0; $lines = @()
function Add($m, $p) { $script:n++; $script:lines += (@{ id = $script:n; method = $m; params = $p } | ConvertTo-Json -Compress -Depth 6) }
function Shot($f) { Add 'ui.screenshot' @{ path = "$r\$f.png" } }
Add 'engine.execute' @{ command = 'app.language.spanish' }
Add 'engine.execute' @{ command = 'file.addPhotos'; params = @{} }
Shot 'a0'; Shot 'a1'
Add 'ui.clickWidget' @{ id = "importDevice:$r\vol\CARD" }
1..12 | ForEach-Object { Shot 'tmp' }
Shot 'b-grid'
Add 'ui.clickWidget' @{ id = 'import:2' }
Add 'ui.key' @{ key = 'E' }
1..8 | ForEach-Object { Shot 'tmp' }
Shot 'c-loupe'
Add 'ui.clickWidget' @{ id = 'button:dialogOk' }
1..20 | ForEach-Object { Shot 'tmp' }
Shot 'd-done'
[IO.File]::WriteAllLines("$r\script.jsonl", $lines)
$env:LIGHTCRAFT_DEVICE_ROOTS = "$r\vol"; $env:LIGHTCRAFT_CONFIG_DIR = "$r\cfg"
$ErrorActionPreference = 'Continue'
& $Exe snapshot --library "$r\lib" --script "$r\script.jsonl" -o "$r\end.png" --size 1600x1000 2>&1 | Tee-Object "$r\log.txt"
Get-ChildItem -Recurse "$r\lib\Originals" | Select-Object FullName | Tee-Object "$r\copied.txt"
Remove-Item "$r\lib" -Recurse -Force -ErrorAction SilentlyContinue
