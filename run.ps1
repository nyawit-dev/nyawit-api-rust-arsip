# Jalankan Nyawit API dari source TANPA Visual Studio / MSVC.
#
# Script ini hanya memastikan shader DXBC untuk gpui_renderer_d3d11
# sudah ada, lalu memanggil `cargo run -p app` seperti biasa.
#
# Toolchain GNU dipilih otomatis lewat rust-toolchain.toml, MinGW
# (w64devkit) sudah ada di PATH user, dan path build diatur di
# .cargo/config.toml. Jadi `cargo run -p app` biasa juga sudah bisa.
#
# Pemakaian:
#   .\run.ps1                # jalankan aplikasi desktop
#   .\run.ps1 --release      # build rilis

$ErrorActionPreference = 'Stop'

$shaders = Join-Path $env:LOCALAPPDATA 'nyawit-dev\gpui-shaders'
if (-not (Test-Path (Join-Path $shaders 'quad_vs.cso'))) {
    & (Join-Path $PSScriptRoot 'scripts\compile-shaders.ps1')
}

$cargoArgs = @('run', '-p', 'app') + $args
& cargo @cargoArgs
