# box-adb fast A-Z installer for Windows (x86_64)
# Usage:
#   irm https://raw.githubusercontent.com/bizbox-asia/box-adb/main/install.ps1 | iex
# Options (when run as a script):
#   .\install.ps1 -Version v0.2.0
#   .\install.ps1 -BinDir "$env:LOCALAPPDATA\Programs\box-adb"
#   .\install.ps1 -FromFile .\box-adb-0.2.0-windows-x86_64.zip
#   .\install.ps1 -NoAliases
#   .\install.ps1 -NoProfile
#   .\install.ps1 -Uninstall

[CmdletBinding()]
param(
    [string]$Version = $env:BOX_ADB_VERSION,
    [string]$BinDir = $(if ($env:BOX_ADB_BIN_DIR) { $env:BOX_ADB_BIN_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\box-adb" }),
    [string]$FromFile = $env:BOX_ADB_ARCHIVE,
    [switch]$NoAliases,
    [switch]$NoProfile,
    [switch]$Uninstall
)

$ErrorActionPreference = "Stop"
try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch {}
$Repo = if ($env:BOX_ADB_REPO) { $env:BOX_ADB_REPO } else { "bizbox-asia/box-adb" }

if ($env:BOX_ADB_NO_ALIASES -eq "1") { $NoAliases = $true }
if ($env:BOX_ADB_NO_SHELL_RC -eq "1") { $NoProfile = $true }

function Write-Info([string]$Msg) { Write-Host "==> $Msg" -ForegroundColor Cyan }
function Write-Ok([string]$Msg)   { Write-Host "[OK] $Msg" -ForegroundColor Green }
function Write-Warn([string]$Msg) { Write-Host "[WARN] $Msg" -ForegroundColor Yellow }

function Remove-ProfileBlock([string]$ProfilePath) {
    if (-not (Test-Path $ProfilePath)) { return }
    $content = Get-Content -Raw -Path $ProfilePath
    if ($content -match "# >>> box-adb >>>") {
        $cleaned = [regex]::Replace($content, "(?ms)\r?\n?# >>> box-adb >>>.*?# <<< box-adb <<<\r?\n?", "`r`n").TrimEnd()
        Set-Content -Path $ProfilePath -Value ($cleaned + "`r`n") -Encoding UTF8
        Write-Ok "Removed box-adb block from $ProfilePath"
    }
}

if ($Uninstall) {
    Write-Info "Uninstalling box-adb..."
    $exe = Join-Path $BinDir "box-adb.exe"
    if (Test-Path $exe) {
        try { & $exe daemon stop 2>$null | Out-Null } catch {}
    }
    if (Test-Path $BinDir) {
        Remove-Item -Recurse -Force $BinDir
        Write-Ok "Removed $BinDir"
    }
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    if ($userPath) {
        $parts = $userPath.Split(";") | Where-Object { $_ -and ($_ -ne $BinDir) }
        [Environment]::SetEnvironmentVariable("Path", ($parts -join ";"), "User")
        Write-Ok "Removed $BinDir from User PATH"
    }
    Remove-ProfileBlock $PROFILE
    Write-Ok "box-adb uninstalled. Restart PowerShell to clear active aliases."
    return
}

# --- 1. Resolve archive ---
$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("box-adb-install-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $TmpDir -Force | Out-Null

try {
    $ArchivePath = $null

    if ($FromFile) {
        if (-not (Test-Path $FromFile)) { throw "Local archive not found: $FromFile" }
        Write-Info "Installing box-adb from local archive: $FromFile"
        $ArchivePath = (Resolve-Path $FromFile).Path
        $LocalSha = "$ArchivePath.sha256"
        if (Test-Path $LocalSha) {
            $Expected = ((Get-Content $LocalSha -First 1).Trim() -split "\s+")[0].ToLower()
            $Actual = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLower()
            if ($Actual -ne $Expected) { throw "SHA-256 mismatch! Expected $Expected, got $Actual" }
            Write-Ok "Verified SHA-256 checksum ($Actual)"
        }
    } else {
        if (-not $Version) {
            Write-Info "Checking latest release for $Repo..."
            $Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "User-Agent" = "box-adb-installer" }
            $Version = $Release.tag_name
            if (-not $Version) {
                throw "Could not find a published release at https://github.com/$Repo/releases. Pass -Version v0.2.0 or -FromFile <zip>."
            }
        }

        $Tag = if ($Version.StartsWith("v")) { $Version } else { "v$Version" }
        $VerNum = $Tag.TrimStart("v")
        $AssetName = "box-adb-$VerNum-windows-x86_64.zip"
        $BaseUrl = "https://github.com/$Repo/releases/download/$Tag"
        $ArchivePath = Join-Path $TmpDir $AssetName
        $ShaPath = Join-Path $TmpDir "$AssetName.sha256"

        Write-Info "Downloading $AssetName ($Tag)..."
        Invoke-WebRequest -Uri "$BaseUrl/$AssetName" -OutFile $ArchivePath -UseBasicParsing

        try {
            Invoke-WebRequest -Uri "$BaseUrl/$AssetName.sha256" -OutFile $ShaPath -UseBasicParsing
            $Expected = ((Get-Content $ShaPath -First 1).Trim() -split "\s+")[0].ToLower()
            $Actual = (Get-FileHash -Path $ArchivePath -Algorithm SHA256).Hash.ToLower()
            if ($Actual -ne $Expected) { throw "SHA-256 mismatch! Expected $Expected, got $Actual" }
            Write-Ok "Verified SHA-256 checksum ($Actual)"
        } catch {
            Write-Warn "Checksum file not available or skipped; continuing."
        }
    }

    # --- 2. Extract ---
    Write-Info "Extracting archive..."
    $ExtractDir = Join-Path $TmpDir "extracted"
    Expand-Archive -Path $ArchivePath -DestinationPath $ExtractDir -Force

    $FoundExe = Get-ChildItem -Path $ExtractDir -Filter "box-adb.exe" -Recurse | Select-Object -First 1
    if (-not $FoundExe) { throw "Archive does not contain box-adb.exe" }
    $BundleDir = $FoundExe.Directory.FullName

    # --- 3. Stop running daemon & install ---
    New-Item -ItemType Directory -Path $BinDir -Force | Out-Null
    $DstExe = Join-Path $BinDir "box-adb.exe"
    if (Test-Path $DstExe) {
        try { & $DstExe daemon stop 2>$null | Out-Null } catch {}
    }

    Copy-Item -Path $FoundExe.FullName -Destination $DstExe -Force
    Write-Ok "Installed $DstExe"

    $SrcMirror = Join-Path $BundleDir "box-mirror.exe"
    if (Test-Path $SrcMirror) {
        Copy-Item -Path $SrcMirror -Destination (Join-Path $BinDir "box-mirror.exe") -Force
        Write-Ok "Installed $(Join-Path $BinDir 'box-mirror.exe')"
    }

    foreach ($Meta in @("LICENSE", "LICENSE-LGPL-2.1", "NOTICE", "BUILD_INFO.txt", "SHA256SUMS")) {
        $SrcMeta = Join-Path $BundleDir $Meta
        if (Test-Path $SrcMeta) {
            Copy-Item -Path $SrcMeta -Destination (Join-Path $BinDir $Meta) -Force
        }
    }

    # --- 4. Add to User PATH ---
    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $PathParts = if ($UserPath) { $UserPath.Split(";") | Where-Object { $_ } } else { @() }
    if ($PathParts -notcontains $BinDir) {
        $NewPath = (@($BinDir) + $PathParts) -join ";"
        [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
        Write-Ok "Added $BinDir to User PATH"
    }
    if (($env:Path.Split(";")) -notcontains $BinDir) {
        $env:Path = "$BinDir;$env:Path"
    }

    # --- 5. Update PowerShell $PROFILE ---
    if (-not $NoProfile) {
        $ProfileDir = Split-Path -Parent $PROFILE
        if ($ProfileDir -and -not (Test-Path $ProfileDir)) {
            New-Item -ItemType Directory -Path $ProfileDir -Force | Out-Null
        }
        if (-not (Test-Path $PROFILE)) {
            New-Item -ItemType File -Path $PROFILE -Force | Out-Null
        }
        Remove-ProfileBlock $PROFILE

        $Lines = @("", "# >>> box-adb >>>")
        if (-not $NoAliases) {
            $Lines += 'Set-Alias -Name adb -Value box-adb.exe'
            $Lines += 'function scrcpy { box-adb.exe mirror @args }'
        }
        $Lines += 'try { box-adb.exe init powershell | Invoke-Expression } catch {}'
        $Lines += "# <<< box-adb <<<"
        Add-Content -Path $PROFILE -Value ($Lines -join "`r`n") -Encoding UTF8
        Write-Ok "Updated PowerShell profile: $PROFILE"
    }

    # --- 6. Start daemon & verify ---
    try { & $DstExe daemon start 2>$null | Out-Null } catch {}
    $InstalledVer = try { (& $DstExe --box-version) } catch { "box-adb" }

    Write-Host ""
    Write-Host "$InstalledVer installed successfully!" -ForegroundColor Green
    Write-Host "  Binary : $DstExe"
    Write-Host ""
    if (-not (Get-Command adb -ErrorAction SilentlyContinue)) {
        Write-Warn "Android Platform Tools 'adb' not found on PATH. Install Android SDK Platform Tools for full adb pass-through."
    }
    Write-Host "Next steps:" -ForegroundColor White
    Write-Host "  1. Restart PowerShell (or run: . `$PROFILE)"
    Write-Host "  2. Check devices: box-adb devices -l"
    Write-Host "  3. Screen mirror: box-adb mirror"
    Write-Host "  4. AI Agent MCP : box-adb mcp"
}
finally {
    if (Test-Path $TmpDir) { Remove-Item -Recurse -Force $TmpDir }
}
