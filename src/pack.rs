use crate::crypto::{stream_file_sha1, text_to_uuid};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::fs;

pub struct Pack {
    pub name: String,
    pub sha1: String,
    pub uuid: String,
    pub size: u64,
    pub path: PathBuf,
}

pub async fn load_pack(path: &Path) -> std::io::Result<Pack> {
    let name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    Ok(Pack {
        uuid: text_to_uuid(&name),
        name,
        sha1: stream_file_sha1(path).await?,
        size: fs::metadata(path).await?.len(),
        path: path.to_path_buf(),
    })
}

pub async fn load_pack_directory(path: &Path) -> std::io::Result<HashMap<String, Pack>> {
    fs::create_dir_all(path).await?;

    let mut packs = HashMap::new();
    let mut entries = fs::read_dir(path).await?;

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();

        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            continue;
        }

        match load_pack(&path).await {
            Ok(pack) => {
                packs.insert(pack.sha1.clone(), pack);
            }
            Err(e) => tracing::error!("Skipping pack file {}: {e}", path.display()),
        }
    }

    Ok(packs)
}

fn pack_by_name(packs: &HashMap<String, Pack>) -> HashMap<&str, &Pack> {
    packs.values().map(|p| (p.name.as_str(), p)).collect()
}

pub fn pack_diff(
    old: &HashMap<String, Pack>,
    new: &HashMap<String, Pack>,
) -> (usize, usize, usize) {
    let (old, new) = (pack_by_name(old), pack_by_name(new));
    let (mut added, mut removed, mut changed) = (0, 0, 0);

    for (name, p) in &new {
        match old.get(name) {
            None => {
                added += 1;
                tracing::info!("pack {name:?} added (uuid {}, sha1 {})", p.uuid, p.sha1);
            }
            Some(o) if o.sha1 != p.sha1 => {
                changed += 1;
                tracing::info!(
                    "pack {name:?} changed (uuid {}, sha1 {} -> {})",
                    p.uuid,
                    o.sha1,
                    p.sha1
                );
            }
            Some(_) => {}
        }
    }

    for (name, o) in &old {
        if !new.contains_key(name) {
            removed += 1;
            tracing::info!("pack {name:?} removed (uuid {}, sha1 {})", o.uuid, o.sha1);
        }
    }

    (added, removed, changed)
}
