use std::env;

use respack::ResourceStore;

const CONFIG: &str = include_str!("../respack-config.ron");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env::set_current_dir(env!("CARGO_MANIFEST_DIR"))?;

    let store = ResourceStore::from_ron(CONFIG, "resource-pack")?;
    let content = store.read("data/test_pack/resource.json")?;
    println!("{}", String::from_utf8(content)?);

    Ok(())
}
