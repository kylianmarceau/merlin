//! Compile the offline snapshot once when building the engine. Profiles with
//! updates or other list selections continue using their own verified cache.
use merlin_adblock_core::{ENGINE_VERSION, Generation, List, digest_hex};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

// Same inputs, order and delimiters as IdentifyBundle in cache.cc. The browser
// recomputes this independently from its embedded manifest on every launch.
fn catalog_identity(lists: &[List], resources: &str) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(format!(
        "MerlinAdblock/{ENGINE_VERSION}/5/css-validation/popup-adapter-1"
    ));
    for list in lists {
        hash.update(format!("{}:{}", list.id.len(), list.id));
        hash.update(digest_hex(list.text.as_bytes()));
        hash.update([list.permissions]);
    }
    hash.update(digest_hex(resources.as_bytes()));
    hash.finalize().into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("expected output path")?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../resources");
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("manifest.json"))?)?;
    assert_eq!(manifest["engine"], ENGINE_VERSION);
    let resources = fs::read_to_string(root.join("resources.json"))?;
    assert_eq!(
        digest_hex(resources.as_bytes()),
        manifest["resources"]["sha256"]
    );
    let mut lists = Vec::new();
    for entry in manifest["sources"].as_array().ok_or("missing sources")? {
        let text = fs::read_to_string(root.join(entry["file"].as_str().ok_or("missing list")?))?;
        assert_eq!(digest_hex(text.as_bytes()), entry["sha256"]);
        lists.push(List {
            id: entry["id"].as_str().ok_or("missing id")?.to_owned(),
            permissions: entry["permissions"]
                .as_u64()
                .ok_or("missing permissions")?
                .try_into()?,
            text,
        });
    }
    let identity = catalog_identity(&lists, &resources);
    let bytes = Generation::build_with_identity(&lists, &resources, identity)?.serialize();
    // Check roundtrip now. The browser independently verifies the same
    // identity, checksum and FlatBuffers before installing the generation.
    Generation::load_with_identity(identity, &resources, &bytes)?;
    let mut data = Vec::with_capacity(36 + identity.len() + bytes.len());
    data.extend_from_slice(b"MAP1");
    data.extend_from_slice(&[0; 32]);
    data.extend_from_slice(&identity);
    data.extend(bytes);
    let digest = Sha256::digest(&data[36..]);
    data[4..36].copy_from_slice(&digest);
    fs::write(path, data)?;
    Ok(())
}
