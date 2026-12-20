// verus-boundary 78753b43febebc6882016c32090159fd3d0f8eb8c923314c8d6ab03ea38795f9 Use PyO3 linker options for the extension and embedded interpreter.
fn main() {
    #[cfg(feature = "python")]
    pyo3_build_config::add_extension_module_link_args();
    #[cfg(all(feature = "embedded", not(feature = "python")))]
    pyo3_build_config::add_python_framework_link_args();
}
