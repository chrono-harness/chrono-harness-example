// verus-boundary 5accc1db7cdec857910b12487be015a77e93d53ae999de52908454b5c746eaef Cargo cfg and PyO3 link directives for the extension and the embedded interpreter.
fn main() {
    println!("cargo::rustc-check-cfg=cfg(verus_keep_ghost)");
    #[cfg(feature = "extension-module")]
    pyo3_build_config::add_extension_module_link_args();
    #[cfg(not(feature = "extension-module"))]
    pyo3_build_config::add_python_framework_link_args();
}
