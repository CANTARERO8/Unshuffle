param(
    [string]$WixBin = "$env:WIX\bin",
    [string]$Exe = 'target\release\unshuffle-rows.exe'
)

$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..\..')
try {
    $version = (Select-String '^version = "([^"]+)"' -Path Cargo.toml).Matches[0].Groups[1].Value
    $exePath = (Resolve-Path -LiteralPath $Exe).Path
    $build = (New-Item -ItemType Directory -Force -Path target\wix).FullName
    $output = (New-Item -ItemType Directory -Force -Path target\installers).FullName

    # Use the app's original 256px PNG for both the shortcut and the Control Panel.
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path 'assets\unshuffle.png').Path)
    $icon = [byte[]](0,0,1,0,1,0,0,0,0,0,1,0,32,0) + [BitConverter]::GetBytes($bytes.Length) +
        [byte[]](22,0,0,0) + $bytes
    [IO.File]::WriteAllBytes("$build\Unshuffle.ico", $icon)

    Add-Type -AssemblyName System.Drawing
    $logo = [Drawing.Image]::FromFile((Resolve-Path 'assets\unshuffle.png').Path)
    try {
        foreach ($name in 'welcome','banner') {
            $welcome = $name -eq 'welcome'
            $height = if ($welcome) { 312 } else { 58 }
            $image = [Drawing.Bitmap]::new(493, $height, [Drawing.Imaging.PixelFormat]::Format24bppRgb)
            $graphics = [Drawing.Graphics]::FromImage($image)
            try {
                $graphics.Clear([Drawing.Color]::White)
                if ($welcome) {
                    $paper = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(250,248,241))
                    $graphics.FillRectangle($paper, 0, 0, 158, 312)
                    $paper.Dispose()
                    $graphics.DrawImage($logo, 29, 105, 100, 100)
                } else {
                    $graphics.DrawImage($logo, 430, 8, 42, 42)
                }
                $image.Save("$build\$name.bmp", [Drawing.Imaging.ImageFormat]::Bmp)
            } finally {
                $graphics.Dispose()
                $image.Dispose()
            }
        }
    } finally {
        $logo.Dispose()
    }

    & "$WixBin\candle.exe" -nologo -arch x64 "-dVersion=$version" "-dBuild=$build" "-dExe=$exePath" -out "$build\Unshuffle.wixobj" packaging\windows\Unshuffle.wxs
    if ($LASTEXITCODE) { throw 'WiX compilation failed.' }
    # ICE91 checks machine-wide installs. The package explicitly rejects ALLUSERS.
    $msi = "$output\Unshuffle-Rows-$version-x64.msi"
    & "$WixBin\light.exe" -nologo -sice:ICE91 -ext "$WixBin\WixUIExtension.dll" -spdb -out $msi "$build\Unshuffle.wixobj"
    if ($LASTEXITCODE) { throw 'MSI linking or validation failed.' }

    # Inspect the actual database without installing or repairing anything on this host.
    $installer = New-Object -ComObject WindowsInstaller.Installer
    $database = $installer.OpenDatabase($msi, 0)
    $defaults = @{ REBOOT = 'ReallySuppress'; MSIRESTARTMANAGERCONTROL = 'DisableShutdown' }
    foreach ($property in $defaults.Keys) {
        $view = $database.OpenView("SELECT Value FROM Property WHERE Property='$property'")
        $view.Execute()
        $row = $view.Fetch()
        $view.Close()
        if (!$row -or $row.StringData(1) -ne $defaults[$property]) {
            throw "Invalid MSI setting for $property."
        }
    }
} finally {
    Pop-Location
}
