//! The embedding app owns its sandbox bridge. Standalone builds use no app sources.

fn main() {
    // MLX 0.32.5 counts the GPU cores; mlx-sys 0.7.0 does not link the framework for that yet.
    println!("cargo:rustc-link-lib=framework=IOKit");
    println!("cargo:rerun-if-env-changed=FLASH_MLX_SANDBOX_BRIDGE");
    let Some(bridge) = std::env::var_os("FLASH_MLX_SANDBOX_BRIDGE") else {
        return;
    };
    let bridge = std::path::PathBuf::from(bridge);
    assert!(
        bridge.is_file(),
        "FLASH_MLX_SANDBOX_BRIDGE must name the app's sandbox source file"
    );
    println!("cargo:rerun-if-changed={}", bridge.display());
    // Passed as an object: the linker would drop an archive member that nothing calls.
    for object in cc::Build::new()
        .cpp(true)
        .file(bridge)
        .compile_intermediates()
    {
        println!("cargo:rustc-link-arg-cdylib={}", object.display());
    }
    println!("cargo:rustc-link-arg-cdylib=-Wl,-framework,Foundation");
}
