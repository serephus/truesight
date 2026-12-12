//! Process-wide rustls crypto provider setup.

/// Installs the *ring* crypto provider as the process default.
///
/// Returns `false` if a provider was already installed.
///
/// rustls 0.23.48 deprecates `ring::default_provider()` because *ring* cannot
/// negotiate post-quantum key exchange. We keep it deliberately: reqwest is
/// built with the `rustls-no-provider` feature and panics unless a provider is
/// installed before the first client is created, and *ring* keeps the build
/// free of the C/cmake toolchain that the post-quantum-capable `aws-lc-rs`
/// provider requires.
#[allow(deprecated)]
pub fn install_ring_crypto_provider() -> bool {
    rustls::crypto::ring::default_provider()
        .install_default()
        .is_ok()
}
