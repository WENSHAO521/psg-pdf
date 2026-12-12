<#
.SYNOPSIS
  Install, run and uninstall PSG PDF's MSI, as a user would (per machine, silently), and, given a
  0.18.x "PSG PDF Suite" MSI, the migration from it (docs/products.md, "Migrating from the suite").
.DESCRIPTION
  Changes the machine: run it on a throwaway VM or CI runner, as an administrator.
  - PSG PDF continues the suite's UpgradeCode, so installing it replaces the suite, including the
    suite's copy of PSG Academic PDF (a retired product).
.EXAMPLE
  pwsh packaging/windows/test-install.ps1 -Dir dist/release -SuiteMsi suite/psg-pdf-0.18.1-beta.7-windows-x64.msi
#>
param(
  [Parameter(Mandatory)] [string] $Dir,
  [string] $SuiteMsi = ''
)
$ErrorActionPreference = 'Stop'
# msiexec resolves a relative package path against its own working directory, not this script's,
# and fails with 1619 ("could not be opened"): hand it an absolute path.
if ($SuiteMsi) { $SuiteMsi = (Resolve-Path -LiteralPath $SuiteMsi).Path }
$Logs = Join-Path ([IO.Path]::GetTempPath()) 'psg-install-logs'
New-Item -ItemType Directory -Force -Path $Logs | Out-Null

function Find-Msi([string] $Stem) {
  $msi = Get-ChildItem -LiteralPath $Dir -Filter "$Stem-*-windows-x64.msi" | Where-Object { $_.Name -match "^$Stem-\d" } | Select-Object -First 1
  if (-not $msi) { throw "no $Stem MSI in $Dir" }
  return $msi.FullName
}
$PdfMsi = Find-Msi 'psg-pdf'
Write-Host "Pagewise: $PdfMsi"

function Step([string] $What) { Write-Host ''; Write-Host "==> $What" }
# Wait for a started process, but not forever: a hung msiexec or app used to hold the runner until
# GitHub lost it ("The hosted runner lost communication"), with no log to say which step hung.
# On a timeout, say what was running, stop it and fail the step with that name.
function Wait-Bounded([System.Diagnostics.Process] $Process, [int] $Seconds, [string] $What, [string] $Log = '') {
  if ($Process.WaitForExit($Seconds * 1000)) { $Process.WaitForExit(); return $Process.ExitCode }
  Write-Host "  $What did not finish in $Seconds s; processes still running:"
  Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match 'msiexec|psg' } |
    Format-Table Id, ProcessName, StartTime -AutoSize | Out-String | Write-Host
  if ($Log -and (Test-Path -LiteralPath $Log)) { Get-Content -LiteralPath $Log -Tail 60 | Write-Host }
  Stop-Process -Id $Process.Id -Force -ErrorAction SilentlyContinue
  throw "$What timed out after $Seconds s"
}
function Invoke-Msi([string] $Verb, [string] $Msi, [string] $Name) {
  $log = Join-Path $Logs ("{0}-{1}-{2}.log" -f $Name, $Verb.TrimStart('/'), (Get-Date -Format 'HHmmssfff'))
  $p = Start-Process msiexec.exe -ArgumentList @($Verb, "`"$Msi`"", '/qn', 'ALLUSERS=1', '/l*v', "`"$log`"") -PassThru
  # Read the handle now, or PowerShell can lose the exit code of a process that has already ended.
  $null = $p.Handle
  $code = Wait-Bounded $p 600 "msiexec $Verb $Name" $log
  return @{ Code = $code; Log = $log }
}
function Install([string] $Msi, [string] $Name) {
  $r = Invoke-Msi '/i' $Msi $Name
  if ($r.Code -notin 0, 3010) { Get-Content -LiteralPath $r.Log -Tail 60 | Write-Host; throw "installing $Name failed ($($r.Code))" }
}
function Uninstall([string] $Msi, [string] $Name) {
  $r = Invoke-Msi '/x' $Msi $Name
  if ($r.Code -notin 0, 3010) { Get-Content -LiteralPath $r.Log -Tail 60 | Write-Host; throw "uninstalling $Name failed ($($r.Code))" }
}
# Programs and Features entries, from both registry views.
function Get-Entries([string] $DisplayName) {
  @('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*') |
    ForEach-Object { Get-ItemProperty -Path $_ -ErrorAction SilentlyContinue } |
    Where-Object { $_.PSObject.Properties['DisplayName'] -and $_.DisplayName -eq $DisplayName }
}
function Get-AppPath([string] $Exe) {
  foreach ($key in "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\$Exe", "HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\App Paths\$Exe") {
    $v = (Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue).'(default)'
    if ($v) { return $v.Trim('"') }
  }
  return $null
}
function Assert-Installed([string] $Name, [string] $Exe, [string[]] $Arguments) {
  $entries = @(Get-Entries $Name)
  if ($entries.Count -ne 1) { throw "expected one '$Name' entry in Programs and Features, found $($entries.Count)" }
  $path = Get-AppPath $Exe
  if (-not $path -or -not (Test-Path -LiteralPath $path)) { throw "$Name's $Exe is not installed (App Paths: '$path')" }
  foreach ($a in $Arguments) {
    $p = Start-Process -FilePath $path -ArgumentList $a -PassThru -WindowStyle Hidden
    $null = $p.Handle
    $code = Wait-Bounded $p 120 "$path $a"
    if ($code -ne 0) { throw "$path $a exited with $code" }
  }
  Write-Host "  $Name installed at $path"
  return $path
}
function Assert-Gone([string] $Name, [string] $Exe, [string] $OldPath) {
  if (@(Get-Entries $Name).Count -ne 0) { throw "'$Name' is still in Programs and Features" }
  if (Get-AppPath $Exe) { throw "$Exe still has an App Paths entry" }
  if ($OldPath -and (Test-Path -LiteralPath $OldPath)) { throw "$OldPath is still there" }
}

Step 'Pagewise alone'
Install $PdfMsi 'psg-pdf'
$pdfExe = Assert-Installed 'Pagewise' 'psg-pdf.exe' @('--version')
if (Get-AppPath 'psg-academic-pdf.exe') { throw 'Pagewise installed psg-academic-pdf.exe' }

Step 'Uninstalling Pagewise'
Uninstall $PdfMsi 'psg-pdf'
Assert-Gone 'Pagewise' 'psg-pdf.exe' $pdfExe

if ($SuiteMsi) {
  Step "Migrating from the PSG PDF Suite ($SuiteMsi)"
  Install $SuiteMsi 'suite'
  $suiteEntries = @(Get-Entries 'PSG PDF Suite')
  if ($suiteEntries.Count -ne 1) { throw "the suite did not install ('PSG PDF Suite' entries: $($suiteEntries.Count))" }
  $suiteAcademic = Get-AppPath 'psg-academic-pdf.exe'
  if (-not $suiteAcademic) {
    $suiteAcademic = Join-Path (Split-Path (Get-AppPath 'psg-pdf.exe')) 'psg-academic-pdf.exe'
  }
  # PSG PDF replaces the suite (major upgrade over the same UpgradeCode).
  Install $PdfMsi 'psg-pdf-over-suite'
  if (@(Get-Entries 'PSG PDF Suite').Count -ne 0) { throw 'the suite is still installed after Pagewise replaced it' }
  # Pagewise was PSG PDF: the upgrade renames the entry rather than leaving one under the old name.
  if (@(Get-Entries 'PSG PDF').Count -ne 0) { throw "a 'PSG PDF' entry is left beside Pagewise" }
  if (Test-Path -LiteralPath $suiteAcademic) { throw "the suite's $suiteAcademic is still there" }
  $pdfExe = Assert-Installed 'Pagewise' 'psg-pdf.exe' @('--version')
  if (Get-AppPath 'psg-academic-pdf.exe') { throw "the suite's psg-academic-pdf.exe is still registered" }
  Uninstall $PdfMsi 'psg-pdf'
  Assert-Gone 'Pagewise' 'psg-pdf.exe' $pdfExe
}

Write-Host ''
Write-Host 'install tests passed'
