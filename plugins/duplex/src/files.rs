//! The files of the plugin, taken and given whole. `Storage` goes over each byte of them, and with a file of 700 KB that is
//! already more work than the client allows in one go. What is asked of the client is the same.

use plugins::api::Area;
use plugins::guest::request;
use plugins::permission::gates::Free;
use plugins::prelude::*;
use serde_bytes::{ByteBuf, Bytes};

/// The place of a call of `Storage` in its list, while it needs no permission.
fn place_of(call: &str) -> Option<u32> {
    let place = Area::Storage.entries().iter().position(|entry| entry.name == call && entry.permission.is_none())?;
    u32::try_from(place).ok()
}

pub fn read(name: &str) -> Option<Vec<u8>> {
    let Some(place) = place_of("read_bytes") else { return Storage.read_bytes(name) };
    request::<Free, _, Option<ByteBuf>>(&(Area::Storage, place, name)).map(ByteBuf::into_vec)
}

/// It says whether there was room.
pub fn write(name: &str, bytes: &[u8]) -> bool {
    let Some(place) = place_of("write_bytes") else { return Storage.write_bytes(name, bytes) };
    request::<Free, _, _>(&(Area::Storage, place, name, Bytes::new(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_the_same_files_as_the_ones_of_the_storage() {
        let _client = plugins::testing::Client::with(crate::Presets::default());
        let bytes: Vec<u8> = (0..=255).cycle().take(70_000).collect();
        assert_eq!((read("a.bin"), write("a.bin", &bytes)), (None, true));
        assert_eq!((Storage.read_bytes("a.bin"), read("a.bin")), (Some(bytes.clone()), Some(bytes)));
        Storage.write_bytes("b.bin", b"two");
        assert_eq!(read("b.bin"), Some(b"two".to_vec()));
        assert!(!write("not/a name", b"x"), "the client still says no");
    }
}
