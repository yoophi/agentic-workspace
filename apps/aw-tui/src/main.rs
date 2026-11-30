#[tokio::main]
async fn main() -> std::io::Result<()> {
    aw_tui::launch(std::env::args_os().skip(1)).await
}
