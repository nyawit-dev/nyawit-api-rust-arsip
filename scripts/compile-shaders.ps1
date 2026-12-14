# Compile shader HLSL milik gpui_renderer_d3d11 menjadi .cso tanpa
# Windows SDK / fxc.exe, dengan memanggil D3DCompile dari
# d3dcompiler_47.dll yang sudah ada di Windows.
#
# Hasilnya dipakai lewat env GPUI_SHADERS_DIR saat build.

$ErrorActionPreference = 'Stop'

$hlsl = $null
$cratesRoot = Join-Path $env:USERPROFILE '.cargo\registry\src'
foreach ($index in (Get-ChildItem $cratesRoot -Directory -ErrorAction SilentlyContinue)) {
    $crate = Get-ChildItem $index.FullName -Directory -Filter 'gpui_renderer_d3d11-*' -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending | Select-Object -First 1
    if ($crate) {
        $hlsl = Join-Path $crate.FullName 'src\shaders.hlsl'
        break
    }
}
$outDir = Join-Path $env:LOCALAPPDATA 'nyawit-dev\gpui-shaders'

if (-not $hlsl -or -not (Test-Path $hlsl)) { throw "shaders.hlsl gpui_renderer_d3d11 tidak ditemukan di $cratesRoot. Jalankan dulu 'cargo fetch'." }
New-Item -ItemType Directory -Force $outDir | Out-Null

$csharp = @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

public static class DxCompiler
{
    [DllImport("d3dcompiler_47.dll", CallingConvention = CallingConvention.StdCall)]
    static extern int D3DCompile(
        byte[] pSrcData, IntPtr SrcDataSize, string pSourceName,
        IntPtr pDefines, IntPtr pInclude,
        string pEntrypoint, string pTarget,
        uint Flags1, uint Flags2,
        out IntPtr ppCode, out IntPtr ppErrorMsgs);

    [UnmanagedFunctionPointer(CallingConvention.StdCall)]
    delegate IntPtr GetBufferPointerFn(IntPtr self);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)]
    delegate UIntPtr GetBufferSizeFn(IntPtr self);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)]
    delegate uint ReleaseFn(IntPtr self);

    static byte[] BlobToBytes(IntPtr blob)
    {
        IntPtr vtable = Marshal.ReadIntPtr(blob);
        var getPtr = (GetBufferPointerFn)Marshal.GetDelegateForFunctionPointer(
            Marshal.ReadIntPtr(vtable, 3 * IntPtr.Size), typeof(GetBufferPointerFn));
        var getSize = (GetBufferSizeFn)Marshal.GetDelegateForFunctionPointer(
            Marshal.ReadIntPtr(vtable, 4 * IntPtr.Size), typeof(GetBufferSizeFn));
        int size = (int)getSize(blob).ToUInt64();
        byte[] data = new byte[size];
        Marshal.Copy(getPtr(blob), data, 0, size);
        return data;
    }

    static void Release(IntPtr com)
    {
        IntPtr vtable = Marshal.ReadIntPtr(com);
        var rel = (ReleaseFn)Marshal.GetDelegateForFunctionPointer(
            Marshal.ReadIntPtr(vtable, 2 * IntPtr.Size), typeof(ReleaseFn));
        rel(com);
    }

    public static byte[] Compile(string sourcePath, string entry, string target, uint flags)
    {
        byte[] src = File.ReadAllBytes(sourcePath);
        IntPtr code, err;
        int hr = D3DCompile(src, (IntPtr)src.Length, sourcePath, IntPtr.Zero, IntPtr.Zero,
                            entry, target, flags, 0, out code, out err);
        string message = "";
        if (err != IntPtr.Zero)
        {
            message = Encoding.ASCII.GetString(BlobToBytes(err)).TrimEnd('\0');
            Release(err);
        }
        if (hr != 0)
            throw new Exception("D3DCompile gagal 0x" + hr.ToString("X8") + " (" + entry + "/" + target + "): " + message);
        byte[] result = BlobToBytes(code);
        Release(code);
        return result;
    }
}
'@

if (-not ('DxCompiler' -as [type])) {
    Add-Type -TypeDefinition $csharp -Language CSharp
}

$modules = @(
    'quad', 'opaque_quad', 'shadow', 'path_tile',
    'underline', 'monochrome_sprite', 'subpixel_sprite', 'polychrome_sprite'
)
$stages = @(
    @('vertex', 'vs'),
    @('fragment', 'ps')
)

# 5 = D3DCOMPILE_DEBUG (1) | D3DCOMPILE_SKIP_OPTIMIZATION (4), sama seperti
# flag /Od /Zi yang dipakai fx c pada build debug.
$flags = [uint32]5

foreach ($module in $modules) {
    foreach ($stage in $stages) {
        $entry = "$($module)_$($stage[0])"
        $target = "$($stage[1])_4_1"
        $name = "$($module)_$($stage[1]).cso"
        $bytes = [DxCompiler]::Compile($hlsl, $entry, $target, $flags)
        [IO.File]::WriteAllBytes((Join-Path $outDir $name), $bytes)
        "{0,-32} {1,8} bytes" -f $name, $bytes.Length
    }
}

"OK -> $outDir"
