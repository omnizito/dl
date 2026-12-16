# Windows integration test. Run only on a machine without an installed copy of DL.
# /NS suppresses shortcuts. /UPDATE during removal preserves jump lists and Run values.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$project = Split-Path -Parent $PSScriptRoot
$release = Join-Path $project 'target\release'
$version = (Get-Content -LiteralPath (Join-Path $project 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).version
$setup = Join-Path $release "bundle\nsis\DL_${version}_x64-setup.exe"
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DL'
$publisher = 'HKCU:\Software\dl'
$product = Join-Path $publisher 'DL'
$priorPublisher = Test-Path -LiteralPath $publisher
$desktopLink = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'DL.lnk'
$menuLink = Join-Path ([Environment]::GetFolderPath('Programs')) 'DL.lnk'
$files = @{
    'DL.exe' = Join-Path $release 'DL.exe'
    'LICENSE' = Join-Path $project 'LICENSE'
    'THIRD_PARTY_NOTICES.md' = Join-Path $project 'THIRD_PARTY_NOTICES.md'
}
if (Get-Process -Name 'DL','RobloxPlayerBeta','RobloxPlayerBeta64','RobloxPlayerInstaller','Windows10Universal' -ErrorAction SilentlyContinue) {
    throw 'Close DL and all Players before the installer test.'
}
foreach ($item in @($setup) + @($files.Values)) {
    if (!(Test-Path -LiteralPath $item -PathType Leaf)) { throw "Missing build output $item" }
}
foreach ($path in @($product, $uninstallKey, $desktopLink, $menuLink,
    (Join-Path $env:LOCALAPPDATA 'DL'),
    'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\DL',
    'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\DL')) {
    if (Test-Path -LiteralPath $path) { throw "Existing DL location found. Leaving it alone. $path" }
}
if ($env:DL_LIVE_TEST -eq '1') { throw 'Run the live Player test separately.' }

function Invoke-DLTestInstaller([string]$File, [string]$Options) {
    $proc = Start-Process -FilePath $File -ArgumentList $Options -WindowStyle Hidden -PassThru -Wait
    if ($proc.ExitCode -ne 0) { throw "Installer exit code $($proc.ExitCode)" }
}

function Get-DLBundleHash([string]$File) {
    # Tauri tags only the copy sent to makensis, then restores the portable build.
    # Predict that exact byte sequence in memory. All other bytes must still match.
    $bytes = [IO.File]::ReadAllBytes($File)
    $text = [Text.Encoding]::ASCII.GetString($bytes)
    $marker = '__TAURI_BUNDLE_TYPE_VAR_UNK'
    $index = $text.IndexOf($marker,[StringComparison]::Ordinal)
    if ($index -lt 0 -or $text.LastIndexOf($marker,[StringComparison]::Ordinal) -ne $index) {
        throw 'Expected one Tauri portable bundle marker. Check the bundler version.'
    }
    [Text.Encoding]::ASCII.GetBytes('__TAURI_BUNDLE_TYPE_VAR_NSS').CopyTo($bytes,$index)
    $stream = [IO.MemoryStream]::new($bytes,$false)
    try { (Get-FileHash -InputStream $stream).Hash } finally { $stream.Dispose() }
}

$temp = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$root = (New-Item -ItemType Directory -Path (Join-Path $temp ('DL-setup-test-' + [guid]::NewGuid().ToString('N')))).FullName
$destination = Join-Path $root 'Test DL'
$remove = Join-Path $destination 'uninstall.exe'
$installed = $false
try {
    # The unquoted /D switch must be last, including when its value has spaces.
    Invoke-DLTestInstaller $setup "/S /NS /D=$destination"
    $registration = Get-ItemProperty -LiteralPath $uninstallKey
    if ($registration.InstallLocation.Trim('"') -ne $destination -or
        $registration.UninstallString.Trim('"') -ne $remove -or
        $registration.DisplayVersion -ne $version -or
        (Get-Item -LiteralPath $product).GetValue('') -ne $destination -or
        !(Test-Path -LiteralPath $remove -PathType Leaf)) {
        throw 'Unexpected installation registration. No uninstaller will be run.'
    }
    $installed = $true
    foreach ($name in $files.Keys) {
        $expected = if ($name -eq 'DL.exe') {
            Get-DLBundleHash $files[$name]
        } else { (Get-FileHash -LiteralPath $files[$name]).Hash }
        $actual = (Get-FileHash -LiteralPath (Join-Path $destination $name)).Hash
        if ($actual -ne $expected) { throw "Installed $name differs from the build" }
        Write-Output "Verified installed $name"
    }
    if ((Test-Path -LiteralPath $desktopLink) -or (Test-Path -LiteralPath $menuLink)) {
        throw 'The installer unexpectedly created a shortcut.'
    }
    Push-Location -LiteralPath $project
    try {
        npm.cmd test -- (Join-Path $destination 'DL.exe')
        if ($LASTEXITCODE -ne 0) { throw 'Installed launcher UI test failed' }
    } finally { Pop-Location }
} finally {
    if ($installed) {
        foreach ($path in @($root,$destination,$remove)) {
            $item = Get-Item -LiteralPath $path
            if ($item.FullName -ne $path -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                throw 'Unexpected test path. Refusing cleanup.'
            }
        }
        if ((Get-Item -LiteralPath $uninstallKey).GetValue('UninstallString').Trim('"') -ne $remove) {
            throw 'Test registration changed. Refusing cleanup.'
        }
        Invoke-DLTestInstaller $remove '/S /UPDATE'
        if ((Test-Path -LiteralPath $destination) -or (Test-Path -LiteralPath $uninstallKey)) {
            throw 'Uninstaller left test files or registration behind.'
        }
        # The regular uninstaller keeps the previous install location. Never request
        # /DELETEAPPDATA, which would also remove the actual WebView profile.
        if (Test-Path -LiteralPath $product) {
            $key = Get-Item -LiteralPath $product
            if ($key.GetValue('') -ne $destination -or $key.SubKeyCount -or
                @($key.GetValueNames() | Where-Object { $_ -notin '','Installer Language' }).Count) {
                throw 'Unexpected registry contents. Refusing cleanup.'
            }
            $key.Close()
            [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKey('Software\dl\DL')
        }
        if (!$priorPublisher -and (Test-Path -LiteralPath $publisher)) {
            $key = Get-Item -LiteralPath $publisher
            if (!$key.SubKeyCount -and !$key.ValueCount) {
                $key.Close()
                [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKey('Software\dl')
            }
        }
        Write-Output 'Temporary installation and registration removed.'
    }
    # Nonrecursive by design. Leave unexpected contents for investigation.
    if (!(Get-ChildItem -LiteralPath $root -Force)) { [IO.Directory]::Delete($root) }
}
Write-Output 'NSIS install, registration, installed UI and removal passed.'
