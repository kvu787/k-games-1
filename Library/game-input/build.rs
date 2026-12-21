// Fails the build unless the GameInput runtime that KGames needs is installed.

#[path = "src/installation.rs"]
mod installation;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/installation.rs");
    match installation::installed_runtime() {
        // GameInput's installer keeps the time that Microsoft built the DLL, so
        // another version installed after a build may look older, and not run
        // this again. Programs check again as they start.
        Ok(path) => println!("cargo::rerun-if-changed={}", path.display()),
        Err(message) => println!("cargo::error={message}"),
    }
}
