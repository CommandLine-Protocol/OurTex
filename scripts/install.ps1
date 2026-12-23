<#
.SYNOPSIS
  OurTeX installer for Windows (x86_64). No administrator rights needed.

.EXAMPLE
  irm https://raw.githubusercontent.com/CommandLine-Protocol/OurTex/main/scripts/install.ps1 | iex

.PARAMETER Version
  Release tag to install, e.g. v0.1.0 (default: latest).
.PARAMETER InstallDir
  Install directory (default: %LOCALAPPDATA%\Programs\OurTeX\bin).
.PARAMETER Repo
  GitHub repository (default: CommandLine-Protocol/OurTex).
.PARAMETER NoModifyPath
  Do not add the install directory to the user PATH.
#>
[CmdletBinding()]
param(
  [string]$Version = $(if ($env:OURTEX_VERSION) { $env:OURTEX_VERSION } else { 'latest' }),
  [string]$InstallDir = $(if ($env:OURTEX_INSTALL_DIR) { $env:OURTEX_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\OurTeX\bin' }),
  [string]$Repo = $(if ($env:OURTEX_REPO) { $env:OURTEX_REPO } else { 'CommandLine-Protocol/OurTex' }),
  [switch]$NoModifyPath
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

function Fail([string]$Message) { Write-Error "error: $Message"; exit 1 }

# 1. Detect OS and architecture
if (-not [Environment]::Is64BitOperatingSystem) { Fail 'OurTeX requires 64-bit Windows.' }
if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') {
  Write-Host 'Note: ARM64 detected; the x86_64 build will run under emulation.'
}
$asset = 'ourtex-windows-x86_64.zip'
$base = if ($Version -eq 'latest') { "https://github.com/$Repo/releases/latest/download" } else { "https://github.com/$Repo/releases/download/$Version" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("ourtex-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null

try {
  # 2. Download
  Write-Host "Downloading $asset ($Version) ..."
  $zip = Join-Path $tmp $asset
  $sums = Join-Path $tmp 'SHA256SUMS'
  try { Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset" -OutFile $zip } catch { Fail "download failed: $base/$asset" }
  try { Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $sums } catch { Fail "could not download checksums: $base/SHA256SUMS" }

  # 3. Verify checksum
  $line = Get-Content $sums | Where-Object { $_ -match ("\s" + [regex]::Escape($asset) + "$") } | Select-Object -First 1
  if (-not $line) { Fail "no checksum listed for $asset" }
  $expected = ($line -split '\s+')[0].ToLower()
  $actual = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLower()
  if ($expected -ne $actual) { Fail "checksum mismatch for $asset`n  expected: $expected`n  actual:   $actual" }
  Write-Host "Checksum OK (sha256 $actual)"

  # 4. Extract
  $extract = Join-Path $tmp 'x'
  Expand-Archive -Path $zip -DestinationPath $extract -Force
  $exe = Get-ChildItem -Path $extract -Recurse -Filter 'ourtex.exe' | Select-Object -First 1
  if (-not $exe) { Fail "the archive did not contain ourtex.exe" }

  # 5. Install into a user-writable directory
  New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
  Copy-Item -Path $exe.FullName -Destination (Join-Path $InstallDir 'ourtex.exe') -Force
  Unblock-File -Path (Join-Path $InstallDir 'ourtex.exe') -ErrorAction SilentlyContinue
  # Tells `ourtex update` that it may replace this binary.
  Set-Content -Path (Join-Path $InstallDir '.ourtex-install') -Value 'install.ps1'
  Write-Host "Installed to $InstallDir\ourtex.exe"

  # 6. Add to the user PATH
  $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
  $entries = @()
  if ($userPath) { $entries = $userPath -split ';' | Where-Object { $_ } }
  $already = $entries | Where-Object { $_.TrimEnd('\') -ieq $InstallDir.TrimEnd('\') }
  if (-not $already -and -not $NoModifyPath) {
    $newPath = (($entries + $InstallDir) -join ';')
    [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
    Write-Host "Added $InstallDir to your user PATH (open a new terminal to pick it up)."
  }
  if (($env:Path -split ';') -notcontains $InstallDir) { $env:Path = "$InstallDir;$env:Path" }

  # 7. Verify
  $version = & (Join-Path $InstallDir 'ourtex.exe') --version
  if ($LASTEXITCODE -ne 0) { Fail 'the installed binary did not run.' }
  Write-Host "$version is ready."
  Write-Host ''
  Write-Host 'Next: install TeX Live if you have not (https://tug.org/texlive/windows.html), then run:  ourtex doctor'
}
finally {
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
