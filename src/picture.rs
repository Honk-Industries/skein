//! Images attached to a message. They are stored in the message's record, so they are copied and
//! deleted with the thread.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// The maximum file size. Base64 encoding increases it by a third, which Anthropic accepts. Other
/// providers may reject it.
const LARGEST: u64 = 5_000_000;
/// The estimated number of tokens per image, until the provider has counted it. The actual number
/// depends on the size and the model.
pub const TOKENS: u64 = 2000;

/// An image attached to a message, encoded in the form that providers accept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub name: String,
    /// The media type, such as `image/png`, determined by the content and not by the file name.
    pub kind: String,
    /// Encoded in Base64, as required by all providers.
    pub data: String,
}

fn kind(raw: &[u8]) -> Option<&'static str> {
    // A WebP file starts with `RIFF`, a four-byte length, then `WEBP`.
    match raw {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

impl Picture {
    pub fn read(path: &Path) -> Result<Self, String> {
        let shown = path.display();
        let bad = |e: std::io::Error| format!("image {shown}: {e}");
        // Opening a named pipe would block until another process writes to it.
        if !std::fs::metadata(path).map_err(bad)?.is_file() {
            return Err(format!("image {shown} is not a regular file"));
        }
        let mut raw = Vec::new();
        // One byte beyond the limit is enough to reject an oversized file without reading it whole.
        File::open(path)
            .and_then(|f| f.take(LARGEST + 1).read_to_end(&mut raw))
            .map_err(bad)?;
        let kind = kind(&raw).ok_or(format!("{shown} is not a PNG, JPEG, GIF or WebP image"))?;
        if raw.len() as u64 > LARGEST {
            return Err(format!(
                "image {shown} is larger than 5 MB; to reduce its size: sips -Z 2000"
            ));
        }
        let name = path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
        Ok(Self {
            name,
            kind: kind.into(),
            data: base64(&raw),
        })
    }

    /// The size of the file, not of its Base64 encoding.
    pub fn bytes(&self) -> usize {
        self.data.trim_end_matches('=').len() * 3 / 4
    }

    /// The image as a data URL, which every supported provider accepts.
    pub fn url(&self) -> String {
        format!("data:{};base64,{}", self.kind, self.data)
    }

    /// The text that precedes the image in the request, so that the user can refer to it by name.
    pub fn label(&self) -> String {
        format!("[picture: {}]", self.name)
    }

    /// The description used in events, without the image data.
    pub fn brief(&self) -> Value {
        json!({"name": self.name, "bytes": self.bytes()})
    }
}

/// Standard Base64 with padding, as the data URL format requires. The dependency allowlist has no
/// encoding crate.
fn base64(raw: &[u8]) -> String {
    const BASE64_ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(raw.len().div_ceil(3) * 4);
    for three in raw.chunks(3) {
        // A group shorter than three bytes is shifted as if the missing bytes were zero.
        let value = three
            .iter()
            .fold(0u32, |value, byte| value << 8 | u32::from(*byte))
            << (8 * (3 - three.len()));
        for index in 0..4 {
            out.push(if index <= three.len() {
                BASE64_ALPHABET[(value >> (18 - 6 * index) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_is_encoded_as_standard_base64() {
        for (raw, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
        ] {
            assert_eq!(base64(raw.as_bytes()), text);
            let picture = Picture {
                name: String::new(),
                kind: String::new(),
                data: text.into(),
            };
            assert_eq!(picture.bytes(), raw.len());
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }
}
