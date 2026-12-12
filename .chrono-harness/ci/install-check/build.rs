fn main() {
    println!("cargo::rustc-check-cfg=cfg(verus_keep_ghost)");
    pyo3_build_config::add_extension_module_link_args();
}
