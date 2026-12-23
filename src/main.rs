// Trait for basic DRM device queries (driver name, etc.).
use drm::Device;
// Trait for display control (connectors, encoders, CRTCs, buffers).
// Renamed because both traits are called `Device`.
use drm::control::Device as ControlDevice;
// Connector types: `connector::Info`, `connector::State`.
use drm::control::connector;

use std::fs::{File, OpenOptions};
use std::os::fd::{AsFd, BorrowedFd};

/// Our handle to the GPU: a wrapper around the opened /dev/dri/cardN file.
/// We wrap `File` in our own type so we're allowed to implement
/// the drm crate's traits on it (newtype pattern).
struct Card(File);

/// Lets the drm crate borrow our file descriptor,
/// because every DRM call is an ioctl on that fd.
impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

// Opt in to the drm traits. Their methods are all default
// implementations built on `as_fd()`, so the bodies stay empty.
impl Device for Card {}
impl ControlDevice for Card {}

fn main() -> std::io::Result<()> {
    // Open the GPU device. Write access is needed to send commands.
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/dri/card1")?;
    let card = Card(file);

    // Ask the kernel for the IDs of all connectors, encoders and CRTCs.
    let resources = card.resource_handles()?;

    // Find the first connector that has a monitor plugged in.
    let mut connected: Option<connector::Info> = None;
    for &connector_handle in resources.connectors() {
        // `false` = use the kernel's cached state, don't re-probe the cable.
        let connector = card.get_connector(connector_handle, false)?;
        if connector.state() == connector::State::Connected {
            connected = Some(connector);
            break;
        }
    }
    // Take the connector out of the Option, or stop if there's no monitor.
    let connector = connected.expect("no connected monitor found");

    // The first mode is the monitor's preferred (safest) mode.
    let mode = connector.modes()[0];
    let (width, height) = mode.size();
    println!(
        "{:?}-{}: {}x{} @ {}Hz",
        connector.interface(),
        connector.interface_id(),
        width,
        height,
        mode.vrefresh()
    );

    // Follow the chain connector -> encoder -> CRTC.
    // The encoder converts the pixel stream into the cable's signal format.
    let encoder_handle = connector
        .current_encoder()
        .expect("connector has no active encoder");
    let encoder = card.get_encoder(encoder_handle)?;

    // The CRTC currently driving this monitor (the one Hyprland is using).
    // We'll borrow it to show our own image, then give it back.
    let crtc_handle = encoder.crtc().expect("encoder is not attached to a CRTC");
    println!(
        "using CRTC {:?} out of {:?}",
        crtc_handle,
        resources.crtcs()
    );

    let mut buffer = card.create_dumb_buffer(
        (u32::from(width), u32::from(height)),
        drm::buffer::DrmFourcc::Xrgb8888,
        32,
    )?;

    let mut mapping = card.map_dumb_buffer(&mut buffer)?;

    for pixel in mapping.chunks_exact_mut(4) {
        pixel.copy_from_slice(&[255, 0, 0, 0]);
    }

    drop(mapping);

    let framebuffer_handle = card.add_framebuffer(&buffer, 24, 32)?;

    println!("{:?}", framebuffer_handle);

    let saved_crtc = card.get_crtc(crtc_handle)?;

    card.set_crtc(
        crtc_handle,
        Some(framebuffer_handle),
        (0, 0),
        &[connector.handle()],
        Some(mode),
    )?;

    std::thread::sleep(std::time::Duration::from_secs(5));

    card.set_crtc(
        crtc_handle,
        saved_crtc.framebuffer(),
        saved_crtc.position(),
        &[connector.handle()],
        saved_crtc.mode(),
    )?;

    card.destroy_framebuffer(framebuffer_handle)?;
    card.destroy_dumb_buffer(buffer)?;

    Ok(())
}
