mod app;
mod config_file;
mod onboard_execution;
mod render;
mod sensors_simulation;
mod simulation;
mod websocket;

use std::sync::Arc;

use nalgebra;
use tokio;
use tokio::sync::{oneshot, watch};

use crate::app::get_app;
use crate::config_file::read_config;
use crate::onboard_execution::start_onboard;
use crate::sensors_simulation::start_sensors;
use crate::websocket::handle_ground_ws_connection;
use blimp_ground_ws_interface::BlimpGroundWebsocketServer;

struct AsyncSyncBridge {
    pub motors_servos_rx: watch::Receiver<([f32; 4], [f32; 12])>,
    pub camera_index_rx: watch::Receiver<u8>,
}

struct SyncAsyncBridge {
    pub pos_rx: watch::Receiver<(f32, f32, f32)>,
    // pub rot_rx: watch::Receiver<(f32, f32, f32)>,
    pub rot_rx: watch::Receiver<nalgebra::Rotation3<f32>>,
}

fn main() {
    let (as_bridge_tx, as_bridge_rx) = oneshot::channel::<AsyncSyncBridge>();
    let (sa_bridge_tx, sa_bridge_rx) = oneshot::channel::<SyncAsyncBridge>();
    let (physics_config_tx, physics_config_rx) = oneshot::channel::<config_file::PhysicsConfig>();

    std::thread::spawn(|| {
        tokio::runtime::Runtime::new().unwrap().block_on(async_main(
            as_bridge_tx,
            sa_bridge_rx,
            physics_config_tx,
        ));
    });

    let physics_config = physics_config_rx
        .blocking_recv()
        .expect("Failed to receive the physics config");

    let mut app = get_app(as_bridge_rx, sa_bridge_tx, physics_config);
    app.run();
}

async fn async_main(
    as_bridge_tx: oneshot::Sender<AsyncSyncBridge>,
    sa_bridge_rx: oneshot::Receiver<SyncAsyncBridge>,
    physics_config_tx: oneshot::Sender<config_file::PhysicsConfig>,
) {
    let config_file = Arc::new(read_config().await.expect("Failed to read the config file"));
    physics_config_tx
        .send(config_file.physics.clone())
        .expect("Failed to send the physics config to the Bevy app");

    let (messages_g2b_tx, messages_b2g_tx, /*events_tx,*/ motors_servos_rx, sensors_tx) =
        start_onboard(config_file.clone()).await;
    let (camera_switch_tx, camera_switch_rx) = watch::channel::<u8>(0);
    camera_switch_tx.send(0).unwrap();

    as_bridge_tx
        .send(AsyncSyncBridge {
            motors_servos_rx,
            camera_index_rx: camera_switch_rx,
        })
        .map_err(|_| "Couldn't send data thourgh async-sync bridge")
        .unwrap();
    let sa_bridge = sa_bridge_rx.await.unwrap();

    start_sensors(sa_bridge.pos_rx, sa_bridge.rot_rx, sensors_tx).await;

    // WebSocket server for visualizations, etc.
    let mut ws_server = BlimpGroundWebsocketServer::new(&config_file.ws_addr);
    ws_server.bind().await.expect("Failed to bind WS server");
    let server_task = tokio::spawn(async move {
        ws_server
            .run(handle_ground_ws_connection(
                messages_g2b_tx,
                messages_b2g_tx,
                camera_switch_tx,
            ))
            .await
            .expect("Error occurred while running WS server");
    });

    println!("Hello, world!");

    tokio::signal::ctrl_c().await.unwrap();
    server_task.abort();
}
