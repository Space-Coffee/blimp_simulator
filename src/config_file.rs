use serde;
use serde_json;
use tokio;

use blimp_onboard_software::config::BlimpAlgoConfig;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PhysicsConfig {
    pub blimp_mass: f32,
    pub gas_volume: f64,
    pub motor_force: f32,
    pub motor_offset_lateral: f32,
    pub motor_offset_axial: f32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ConfigFile {
    pub main_algo_config: BlimpAlgoConfig,
    pub ws_addr: String,
    pub physics: PhysicsConfig,
}

pub async fn read_config() -> Result<ConfigFile, String> {
    tokio::fs::read_to_string("config.json")
        .await
        .map_err(|err| err.to_string())
        .and_then(|config_str| {
            serde_json::from_str::<ConfigFile>(&config_str).map_err(|err| err.to_string())
        })
}
