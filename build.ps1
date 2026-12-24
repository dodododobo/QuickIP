param([switch]$Test)
$ErrorActionPreference = 'Stop'
$framework = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
Push-Location $PSScriptRoot
try {
    $options = @(
        '/nologo', '/optimize+', '/codepage:65001', '/warnaserror+',
        '/r:System.Web.Extensions.dll', '/r:System.Xaml.dll',
        "/r:$framework\WPF\WindowsBase.dll",
        "/r:$framework\WPF\PresentationCore.dll",
        "/r:$framework\WPF\PresentationFramework.dll",
        '/resource:Main.xaml,Main.xaml','/resource:Quick.xaml,Quick.xaml'
    )
    if ($Test) {
        $options += '/target:exe','/out:Checks.exe','/main:QuickIP.Checks','Checks.cs'
    } else {
        $options += '/target:winexe','/out:QuickIP.exe','/win32manifest:app.manifest','/win32icon:QuickIP.ico'
    }
    & "$framework\csc.exe" @options App.cs Configuration.cs Network.cs Preferences.cs Quick.cs Tray.cs
    if ($LASTEXITCODE -ne 0) { throw "Build failed ($LASTEXITCODE)" }
    if ($Test) {
        & '.\Checks.exe'
        if ($LASTEXITCODE -ne 0) { throw "Checks failed ($LASTEXITCODE)" }
    }
} finally {
    Pop-Location
}
