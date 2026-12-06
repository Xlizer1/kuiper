use drm::Device;
use drm::control::Device as ControlDevice;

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

    for &handle in res.connectors() {
        let conn = card.get_connector(handle, false)?;
        for mode in conn.modes() {
            let (width, height) = mode.size();
            let refresh_rate = mode.vrefresh();
            println!(
                "connector: {:?}-{}, width: {:?}, height: {:?}, refresh rate: {:?}",
                conn.interface(),
                conn.interface_id(),
                width,
                height,
                refresh_rate
            );
        }
    }

    Ok(())
}
