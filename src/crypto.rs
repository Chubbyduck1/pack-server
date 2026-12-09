use sha1::{Digest, Sha1};
use std::path::Path;
use tokio::fs::File;
use tokio::io::AsyncReadExt;
use uuid::Uuid;

pub async fn stream_file_sha1(path: impl AsRef<Path>) -> std::io::Result<String> {
    let mut file = File::open(path).await?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 8192];

    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(hex::encode(hasher.finalize()))
}

pub fn text_to_uuid(hash: &str) -> String {
    Uuid::new_v5(&Uuid::NAMESPACE_DNS, hash.as_bytes()).to_string()
}
