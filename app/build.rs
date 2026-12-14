//! Embed ikon Windows (.ico) ke binary lewat resource compiler.
//! Di platform lain build script ini tidak melakukan apa-apa.
//! `embed-resource` dipakai (sudah ada di Cargo.lock sebagai
//! dependensi transitif) alih-alih `winres` agar tidak menambah
//! crate baru yang belum ter-cache.

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/nyawit-api.ico");
    #[cfg(windows)]
    {
        let result = embed_resource::compile("app.rc", embed_resource::NONE);
        if let embed_resource::CompilationResult::Failed(error) = result {
            println!("cargo:warning=gagal embed ikon Windows: {error}");
        }
    }
}
