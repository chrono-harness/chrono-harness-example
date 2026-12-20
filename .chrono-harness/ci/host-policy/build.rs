// verus-boundary f2fc81c5cd6f3360d78e4243161819ddc58da635c5362fe7ba7115b994d552e7 Emit PyO3 extension linker flags and the embedded test interpreter search path.
fn main() {
    pyo3_build_config::add_extension_module_link_args();
    #[cfg(not(feature = "extension-module"))]
    pyo3_build_config::add_python_framework_link_args();
}
