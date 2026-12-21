param(
  [Parameter(Mandatory)][string]$Destination,
  [string]$Target = 'x86_64-pc-windows-msvc'
)

$dest = $Destination
$ErrorActionPreference = 'Stop'
$metadataJson = cargo metadata --locked --format-version 1 --filter-platform $Target
if ($LASTEXITCODE -ne 0) { throw 'Could not read dependency metadata' }
$meta = ($metadataJson -join "`n") | ConvertFrom-Json
$app = @($meta.packages | Where-Object name -eq 'modavd-rust-manager')
if ($app.Count -ne 1) { throw 'Could not identify the application version' }
$notices = Join-Path $dest 'THIRD-PARTY'
New-Item -Type Directory -Force $notices | Out-Null
$binary = Join-Path $meta.target_directory "$Target/release/modavd-rust-manager.exe"
Copy-Item -LiteralPath $binary -Destination $dest
Copy-Item -LiteralPath README.md -Destination $dest
Get-ChildItem -File | Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE)([.-].*)?$' } |
  ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $dest }
$rows = foreach ($p in $meta.packages | Where-Object { $_.source } | Sort-Object name, version) {
  $dir = Split-Path -Parent $p.manifest_path
  $key = "$($p.name)-$($p.version)"
  # Preserve bundled font and other nested notices as well as root licenses.
  $files = @(Get-ChildItem -LiteralPath $dir -File -Recurse | Where-Object {
    $_.Name -match '(?i)(licen[cs]e|copyright|(^|[-_.])(copying|notice|ofl|ufl)([-_.]|$))' -and
    $_.Extension -notin @('.rs','.c','.h','.ttf','.otf','.json','.png')
  })
  if ($p.name -eq 'epaint_default_fonts') {
    # The Hack font license is named Hack-Regular.txt; preserve all four notices.
    $files += Get-ChildItem -LiteralPath (Join-Path $dir 'fonts') -Filter '*.txt' -File
  }
  if ($p.license_file) {
    $explicit = Join-Path $dir $p.license_file
    if (Test-Path -LiteralPath $explicit -PathType Leaf) { $files += Get-Item -LiteralPath $explicit }
  }
  foreach ($item in $files | Sort-Object FullName -Unique) {
    $rel = [IO.Path]::GetRelativePath($dir, $item.FullName)
    if ($rel.StartsWith('..') -or [IO.Path]::IsPathRooted($rel)) { continue }
    $out = Join-Path $notices "$key/$rel"
    New-Item -Type Directory -Force (Split-Path -Parent $out) | Out-Null
    Copy-Item -LiteralPath $item.FullName -Destination $out
  }
  "$key`t$($p.license)`t$($p.repository)"
}
$rows | Set-Content -LiteralPath (Join-Path $notices 'DEPENDENCIES.tsv') -Encoding utf8
$exe = Join-Path $dest 'modavd-rust-manager.exe'
$digest = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant()
"$digest  modavd-rust-manager.exe" | Set-Content -LiteralPath (Join-Path $dest 'SHA256SUMS.txt') -Encoding ascii
[pscustomobject]@{ Version = $app[0].version; ExecutableSha256 = $digest }
