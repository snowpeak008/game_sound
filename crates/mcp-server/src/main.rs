use std::io;

use timbre_mcp_server::McpServer;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = McpServer::production()?;
    let stdin = io::stdin();
    let stdout = io::stdout();
    server.run(stdin.lock(), stdout.lock())?;
    Ok(())
}
