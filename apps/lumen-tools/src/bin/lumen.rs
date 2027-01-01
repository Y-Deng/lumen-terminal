fn main() {
    lumen_plugin_host::activation::cli_if_requested(lumen_tools::POLICY);
    lumen_media::commands::cli::main();
}
