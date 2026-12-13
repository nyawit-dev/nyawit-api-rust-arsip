//! Inisialisasi logging terstruktur (tracing) untuk app dan CLI.
//! Level diatur env `RUST_LOG`, mis. `RUST_LOG=debug`.

pub fn init() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
}
