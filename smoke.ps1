param(
    [string]$ExePath = (Join-Path $PSScriptRoot 'target\release\goudan-music.exe'),
    [string]$OutDir = (Join-Path $PSScriptRoot 'target\smoke')
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class RpSmoke {
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr p, uint f);
    public struct POINT { public int X, Y; }
    public struct RECT { public int L, T, R, B; }
}
'@

function Get-Canvas([IntPtr]$main) {
    $child = [RpSmoke]::GetWindow($main, 5)
    while ($child -ne [IntPtr]::Zero) {
        $sb = New-Object System.Text.StringBuilder 128
        [RpSmoke]::GetClassName($child, $sb, 128) | Out-Null
        if ($sb.ToString() -eq 'NWG_EXTERN_CANVAS') { return $child }
        $child = [RpSmoke]::GetWindow($child, 2)
    }
    throw 'canvas child not found'
}

function Start-App([string[]]$arguments) {
    if ($arguments -and $arguments.Count -gt 0) {
        $p = Start-Process -FilePath $ExePath -ArgumentList $arguments -PassThru
    } else {
        $p = Start-Process -FilePath $ExePath -PassThru
    }
    for ($i = 0; $i -lt 60 -and $p.MainWindowHandle -eq [IntPtr]::Zero; $i++) {
        Start-Sleep -Milliseconds 200
        $p.Refresh()
    }
    if ($p.MainWindowHandle -eq [IntPtr]::Zero) { throw 'main window did not appear' }
    Start-Sleep -Milliseconds 900
    [RpSmoke]::ShowWindow($p.MainWindowHandle, 9) | Out-Null
    return $p
}

function Get-Client([IntPtr]$h) {
    $r = New-Object RpSmoke+RECT
    [RpSmoke]::GetClientRect($h, [ref]$r) | Out-Null
    return @($r.R, $r.B)
}

function Save-Shot([IntPtr]$canvas, [string]$name) {
    $size = Get-Client $canvas
    $w = $size[0]; $h = $size[1]
    $origin = New-Object RpSmoke+POINT
    [RpSmoke]::ClientToScreen($canvas, [ref]$origin) | Out-Null
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($origin.X, $origin.Y, 0, 0, (New-Object System.Drawing.Size($w, $h)))
    $path = Join-Path $OutDir $name
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    return (Get-FileHash -Algorithm SHA256 -LiteralPath $path).Hash
}

function Click-Canvas([IntPtr]$canvas, [int]$x, [int]$y) {
    $origin = New-Object RpSmoke+POINT
    [RpSmoke]::ClientToScreen($canvas, [ref]$origin) | Out-Null
    [RpSmoke]::SetCursorPos($origin.X + $x, $origin.Y + $y) | Out-Null
    Start-Sleep -Milliseconds 100
    $lp = [IntPtr](($y -shl 16) -bor $x)
    [RpSmoke]::PostMessage($canvas, 0x0201, [IntPtr]1, $lp) | Out-Null
    Start-Sleep -Milliseconds 80
    [RpSmoke]::SetCursorPos($origin.X + $x, $origin.Y + $y) | Out-Null
    [RpSmoke]::PostMessage($canvas, 0x0202, [IntPtr]0, $lp) | Out-Null
    Start-Sleep -Milliseconds 600
}

function Stop-App([System.Diagnostics.Process]$p) {
    $p.CloseMainWindow() | Out-Null
    Start-Sleep -Milliseconds 500
    if (-not $p.HasExited) { $p.Kill() }
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
if (-not (Test-Path -LiteralPath $ExePath)) { throw "release exe missing: $ExePath" }

# Settings view: open gear, scroll, screenshot must differ from home.
$p = Start-App @()
try {
    $cv = Get-Canvas $p.MainWindowHandle
    $size = Get-Client $cv
    $baseHash = Save-Shot $cv 'home.png'
    Click-Canvas $cv ($size[0] - 164) 32
    $origin = New-Object RpSmoke+POINT
    [RpSmoke]::ClientToScreen($cv, [ref]$origin) | Out-Null
    [RpSmoke]::SetCursorPos($origin.X + 760, $origin.Y + 400) | Out-Null
    for ($i = 0; $i -lt 4; $i++) {
        $lp = [IntPtr](($origin.Y + 350) -shl 16 -bor ($origin.X + 760))
        [RpSmoke]::PostMessage($cv, 0x020A, [IntPtr](-120 -shl 16), $lp) | Out-Null
        Start-Sleep -Milliseconds 70
    }
    Start-Sleep -Milliseconds 400
    $settings = Save-Shot $cv 'settings.png'
    if ($baseHash -eq $settings) { throw 'settings view did not change' }
    $mem = [math]::Round($p.PrivateMemorySize64 / 1MB, 2)
    if ($mem -ge 20) { throw "memory budget exceeded: $mem MB" }
} finally { Stop-App $p }

# Immersive view: launch with temporary WAV, click expand, screenshot must differ.
$wav = Join-Path $OutDir 'smoke.wav'
$rate = 44100; $samples = $rate * 12
$fs = [System.IO.File]::Create($wav)
$bw = New-Object System.IO.BinaryWriter($fs)
$dataLen = $samples * 4
$bw.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $bw.Write([int](36 + $dataLen))
$bw.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $bw.Write([int]16)
$bw.Write([int16]1); $bw.Write([int16]2); $bw.Write([int]$rate); $bw.Write([int]($rate * 4))
$bw.Write([int16]4); $bw.Write([int16]16)
$bw.Write([Text.Encoding]::ASCII.GetBytes('data')); $bw.Write([int]$dataLen)
for ($i = 0; $i -lt $samples; $i++) { $bw.Write([int16]0); $bw.Write([int16]0) }
$bw.Close(); $fs.Close()
$p = Start-App @('"' + $wav + '"')
try {
    $cv = Get-Canvas $p.MainWindowHandle
    $size = Get-Client $cv
    $baseHash = Save-Shot $cv 'playing.png'
    Click-Canvas $cv ($size[0] - 45) ($size[1] - 52)
    Start-Sleep -Milliseconds 700
    $immersive = Save-Shot $cv 'immersive.png'
    if ($baseHash -eq $immersive) { throw 'immersive view did not change' }
    $gdi = [RpSmoke]::GetGuiResources($p.Handle, 0)
    $user = [RpSmoke]::GetGuiResources($p.Handle, 1)
    $mem = [math]::Round($p.PrivateMemorySize64 / 1MB, 2)
    if ($mem -ge 20) { throw "memory budget exceeded: $mem MB" }
    Write-Output "SMOKE PASS settings=changed immersive=changed mem_mb=$mem gdi=$gdi user=$user"
} finally {
    Stop-App $p
    Remove-Item -LiteralPath $wav -Force -ErrorAction SilentlyContinue
}
