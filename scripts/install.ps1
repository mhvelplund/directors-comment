# Installs the dc binary from a GitHub release (Windows x86-64).
#   irm https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.ps1 | iex
#   & ([scriptblock]::Create((irm <url>))) -Version v0.2.0
# $env:DC_INSTALL_DIR chooses the directory (default $HOME\.local\bin).
param([string]$Version = "latest")
$ErrorActionPreference = "Stop"

$repo = "mhvelplund/directors-comment"
$dir = if ($env:DC_INSTALL_DIR) { $env:DC_INSTALL_DIR } else { Join-Path $HOME ".local\bin" }
$asset = "dc-x86_64-pc-windows-msvc.exe"
$base = if ($Version -eq "latest") { "https://github.com/$repo/releases/latest/download" } else { "https://github.com/$repo/releases/download/$Version" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
  Invoke-WebRequest "$base/$asset" -OutFile (Join-Path $tmp $asset)
  # Download to a file: .Content is a byte[] for application/octet-stream, which GitHub serves for release assets.
  Invoke-WebRequest "$base/SHA256SUMS" -OutFile (Join-Path $tmp "SHA256SUMS")
  $sums = Get-Content (Join-Path $tmp "SHA256SUMS")
  $expected = ($sums | Where-Object { $_ -match [regex]::Escape($asset) + '\s*$' } | Select-Object -First 1) -split '\s+' | Select-Object -First 1
  $actual = (Get-FileHash (Join-Path $tmp $asset) -Algorithm SHA256).Hash.ToLower()
  if (-not $expected -or $expected.ToLower() -ne $actual) { throw "checksum mismatch for $asset" }
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  Copy-Item (Join-Path $tmp $asset) (Join-Path $dir "dc.exe") -Force
  Write-Host "Installed $(& (Join-Path $dir 'dc.exe') --version) to $dir\dc.exe"
  if (($env:PATH -split ';') -notcontains $dir) { Write-Host "Add $dir to your PATH." }
} finally { Remove-Item -Recurse -Force $tmp }
