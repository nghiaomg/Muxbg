[CmdletBinding()]
param(
    [string]$Destination = (Join-Path $env:USERPROFILE ".cargo\bin"),
    [switch]$DebugBuild
)

$ErrorActionPreference = "Stop"

if ([Console]::OutputEncoding.WebName -ne "utf-8") {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo was not found on PATH; install Rust from https://rustup.rs first"
}

function Write-Success {
    param(
        [string]$Version,
        [string]$Location,
        [string]$PathState,
        [string]$Note
    )
    Write-Host ""
    Write-Host "  ╭──────────────────────────────────────────╮" -ForegroundColor Cyan
    Write-Host "  │  ▐█▛  muxbg                              │" -ForegroundColor Cyan
    Write-Host "  │       resilient terminal multiplexer     │" -ForegroundColor DarkGray
    Write-Host "  ╰──────────────────────────────────────────╯" -ForegroundColor Cyan
    $entries = @(
        @("version", $Version),
        @("path", $Location),
        @("binaries", "muxbg · muxbg-server · muxbg-holder"),
        @("shell", $PathState)
    )
    if ($Note) {
        $entries += ,@("note", $Note)
    }
    foreach ($entry in $entries) {
        Write-Host ("     {0,-8}  " -f $entry[0]) -NoNewline -ForegroundColor DarkGray
        Write-Host $entry[1]
    }
    Write-Host ""
    Write-Host "     " -NoNewline
    Write-Host '$' -NoNewline -ForegroundColor Green
    Write-Host " muxbg"
    Write-Host ""
}

$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    if ($DebugBuild) {
        cargo build --workspace
        $BinDir = Join-Path $Root "target\debug"
    } else {
        cargo build --release --workspace
        $BinDir = Join-Path $Root "target\release"
    }
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }
    New-Item -ItemType Directory -Force -Path $Destination | Out-Null
    foreach ($Name in @("muxbg.exe", "muxbg-server.exe", "muxbg-holder.exe")) {
        Copy-Item (Join-Path $BinDir $Name) (Join-Path $Destination $Name) -Force
    }
    $Version = (& (Join-Path $Destination "muxbg.exe") --version) -replace '^muxbg\s+', ''
    $PathState = if (($env:PATH -split ';') -contains $Destination) { "ready" } else { "add $Destination to PATH" }
    Write-Success -Version $Version -Location $Destination -PathState $PathState -Note "the Muxbg runtime currently requires a Unix platform; this install is for development and unit tests"
} finally {
    Pop-Location
}
