#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod board;
mod claude;
mod files;
mod link;
mod picture;
mod tools;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        return runtime.block_on(link::mcp::serve());
    }
    if runtime.block_on(link::call(link::FOCUS, serde_json::Value::Null)).is_some() {
        return Ok(());
    }
    std::fs::create_dir_all(files::home())?;
    app::start(runtime)?;
    Ok(())
}
