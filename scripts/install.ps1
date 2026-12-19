# Installs dc, or only the named language delegates, from a GitHub release (Windows x86-64).
#   irm https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.ps1 | iex
#   & ([scriptblock]::Create((irm <url>))) -Version v0.2.0
#   & ([scriptblock]::Create((irm <url>))) -Version v0.3.0 -Delegate rust,go   # only those delegates (not dc)
#   ... -DryRun                                                                # print assets and URLs, download nothing
# Delegates: go rust typescript javascript python c cpp shell markdown. dc finds them in DC_DELEGATE_DIR or on PATH.
# $env:DC_INSTALL_DIR chooses the directory (default $HOME\.local\bin).
param([string]$Version = "latest", [string[]]$Delegate = @(), [switch]$DryRun)
$ErrorActionPreference = "Stop"

$repo = "mhvelplund/directors-comment"
$known = "go", "rust", "typescript", "javascript", "python", "c", "cpp", "shell", "markdown"
$dir = if ($env:DC_INSTALL_DIR) { $env:DC_INSTALL_DIR } else { Join-Path $HOME ".local\bin" }
$target = "x86_64-pc-windows-msvc"
$base = if ($Version -eq "latest") { "https://github.com/$repo/releases/latest/download" } else { "https://github.com/$repo/releases/download/$Version" }

# `-File` hands -Delegate rust,go over as one string, so split on commas too.
$Delegate = @($Delegate | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
foreach ($name in $Delegate) {
  if ($known -notcontains $name) { throw "unknown delegate '$name' (known: $($known -join ' '))" }
}
# One asset / installed-name pair per binary to install.
$items = if ($Delegate.Count -eq 0) { , @{ Asset = "dc-$target.exe"; Name = "dc.exe" } }
         else { $Delegate | ForEach-Object { @{ Asset = "dc-$_-$target.exe"; Name = "dc-$_.exe" } } }

if ($DryRun) {
  foreach ($item in $items) { Write-Host "$($item.Asset) $base/$($item.Asset) -> $(Join-Path $dir $item.Name)" }
  Write-Host "SHA256SUMS $base/SHA256SUMS"
  return
}

$tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
  # Download to a file: .Content is a byte[] for application/octet-stream, which GitHub serves for release assets.
  Invoke-WebRequest "$base/SHA256SUMS" -OutFile (Join-Path $tmp "SHA256SUMS")
  $sums = Get-Content (Join-Path $tmp "SHA256SUMS")
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  foreach ($item in $items) {
    $asset = $item.Asset
    Invoke-WebRequest "$base/$asset" -OutFile (Join-Path $tmp $asset)
    $expected = ($sums | Where-Object { $_ -match [regex]::Escape($asset) + '\s*$' } | Select-Object -First 1) -split '\s+' | Select-Object -First 1
    $actual = (Get-FileHash (Join-Path $tmp $asset) -Algorithm SHA256).Hash.ToLower()
    if (-not $expected -or $expected.ToLower() -ne $actual) { throw "checksum mismatch for $asset" }
    Copy-Item (Join-Path $tmp $asset) (Join-Path $dir $item.Name) -Force
    if ($item.Name -eq "dc.exe") { Write-Host "Installed $(& (Join-Path $dir 'dc.exe') --version) to $dir\dc.exe" }
    else { Write-Host "Installed $($item.Name) to $(Join-Path $dir $item.Name)" }
  }
  if (($env:PATH -split ';') -notcontains $dir) { Write-Host "Add $dir to your PATH." }
} finally { Remove-Item -Recurse -Force $tmp }
