// verus-boundary a56cd63a4d277404069603c362021fe678019a60452594dd04298462e0a86e75 Cargo cfg declaration and PyO3 linker configuration.
fn main() {
    println!("cargo::rustc-check-cfg=cfg(verus_keep_ghost)");
    pyo3_build_config::add_extension_module_link_args();
}
