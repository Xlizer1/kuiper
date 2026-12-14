use drm::Device;
use drm::control::Device as ControlDevice;

use drm::control::connector;
use std::fs::File;
use std::fs::OpenOptions;
use std::os::fd::AsFd;
use std::os::fd::BorrowedFd;

struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

impl Device for Card {}

impl ControlDevice for Card {}

fn main() -> std::io::Result<()> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/dri/card1")?;

    let card = Card(file);

    let res = card.resource_handles()?;
    let mut connected_monitor: Option<connector::Info> = None;

    for &handle in res.connectors() {
        let conn = card.get_connector(handle, false)?;
        if conn.state() == connector::State::Connected {
            connected_monitor = Some(conn);
            break;
        }
    }

    let conn = connected_monitor.expect("no connected monitor found");
    let mode = conn.modes()[0];
    let (width, height) = mode.size();
    println!(
        "{:?}-{}: {}x{} @ {:?}hz",
        conn.interface(),
        conn.interface_id(),
        width,
        height,
        mode.vrefresh()
    );

    Ok(())
}
