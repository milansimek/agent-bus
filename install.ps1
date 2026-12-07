# Install agent-bus on Windows (PowerShell):
#   irm https://raw.githubusercontent.com/milansimek/agent-bus/main/install.ps1 | iex
$ErrorActionPreference = 'Stop'

$Repo = 'milansimek/agent-bus'
$InstallDir = if ($env:AGENT_BUS_INSTALL_DIR) { $env:AGENT_BUS_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\agent-bus' }
$Version = $env:AGENT_BUS_VERSION

if (-not $Version) {
    $Release = Invoke-RestMethod "https://api.github.com/repos/$Repo/releases/latest"
    $Version = $Release.tag_name
}

$Archive = "agent-bus-$Version-x86_64-pc-windows-msvc.zip"
$Url = "https://github.com/$Repo/releases/download/$Version/$Archive"
$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("agent-bus-" + [System.Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $TmpDir -Force | Out-Null

try {
    $ZipPath = Join-Path $TmpDir $Archive
    Write-Host "Downloading $Archive..."
    Invoke-WebRequest -Uri $Url -OutFile $ZipPath
    Expand-Archive -Path $ZipPath -DestinationPath $TmpDir -Force

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    Copy-Item (Join-Path $TmpDir 'agent-bus.exe') (Join-Path $InstallDir 'agent-bus.exe') -Force
    Write-Host "Installed $(Join-Path $InstallDir 'agent-bus.exe')"

    if ($env:AGENT_BUS_NO_SKILL -ne '1') {
        $SkillUrl = "https://raw.githubusercontent.com/$Repo/$Version/skills/agent-bus/SKILL.md"
        $SkillTmp = Join-Path $TmpDir 'SKILL.md'
        Invoke-WebRequest -Uri $SkillUrl -OutFile $SkillTmp
        foreach ($Dir in @(
            (Join-Path $HOME '.agents\skills\agent-bus'),
            (Join-Path $HOME '.claude\skills\agent-bus')
        )) {
            New-Item -ItemType Directory -Path $Dir -Force | Out-Null
            Copy-Item $SkillTmp (Join-Path $Dir 'SKILL.md') -Force
            Write-Host "Installed skill to $(Join-Path $Dir 'SKILL.md')"
        }
    }

    Write-Host ""
    Write-Host "Add $InstallDir to your user PATH if needed, then run 'agent-bus --help'."
} finally {
    Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
}
