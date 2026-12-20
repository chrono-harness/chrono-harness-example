// verus-boundary 05d99db77b84e7ecc57365fe24a2e079881a759527ab3f585f20b07fb481f8da Emit the PyO3 extension link flags for the Python build.
fn main() {
    #[cfg(feature = "python")]
    pyo3_build_config::add_extension_module_link_args();
}
