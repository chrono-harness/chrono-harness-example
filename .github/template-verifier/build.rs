// verus-boundary a6c5a3990e9158e793c87e8994791c3c3514c0aa30a5f50c9d641d110181811d Configure Cargo to link PyO3 to the extension loader or the embedded interpreter.
fn main() {
    #[cfg(feature = "extension-module")]
    pyo3_build_config::add_extension_module_link_args();
    #[cfg(not(feature = "extension-module"))]
    pyo3_build_config::add_python_framework_link_args();
}
