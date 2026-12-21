fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if box_mcp::print_help_if_requested(&args) {
        return;
    }
    box_mcp::run_stdio();
}
