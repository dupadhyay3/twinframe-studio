//! Runs the stand-in of the platforms, to try the app without accounts:
//!
//! ```sh
//! cargo run -p twinframe-platforms --example stand-in
//! twinframe-studio --platform-server http://127.0.0.1:47900
//! ```
//!
//! Streams go to `rtmp://127.0.0.1:19360/live`. Open the page `/stand-in/end` to end
//! them as on the websites, and `/stand-in/start` to show them on those other than
//! YouTube.

#[path = "../tests/stand_in/mod.rs"]
mod stand_in;

fn main() {
    let server = stand_in::StandIn::start(47900);
    println!("The platforms are at {}", server.address);
    loop {
        std::thread::park();
    }
}
