//! Dedicated server bootstrap with validated region loading.

use ash_core::World;
use ash_data::RegionAsset;
use ash_server::RegionSession;
use std::{env, error::Error, fs};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let region_path = env::args()
        .nth(1)
        .unwrap_or_else(|| "assets/regions/starter-field.json".to_owned());
    let source = fs::read_to_string(&region_path)?;
    let asset = RegionAsset::from_json(&source)?;
    let mut world = World::new();
    let spawned = world.load_region(&asset)?;
    let sessions = RegionSession::new(asset.region.id);

    println!("Ashenvale dedicated server bootstrap");
    println!("Region: {}", asset.region.id.0);
    println!(
        "Dimensions: {}x{} tiles ({} world units per tile)",
        asset.region.width, asset.region.height, asset.region.tile_size
    );
    println!("Runtime entities instantiated: {}", spawned.len());
    println!("Region collision grid installed.");
    println!(
        "Player capacity: {}/{}",
        sessions.player_count(),
        sessions.capacity()
    );
    println!("Network transport and authentication are not enabled yet.");
    Ok(())
}
