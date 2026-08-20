use std::time::Duration;

use bevy::prelude::*;
use bevy::winit::{UpdateMode, WinitSettings};
use respack::{RespackPlugin, RespackStore};

const CONFIG: &str = include_str!("../respack-config.ron");

fn main() {
    let store = RespackStore::from_ron(CONFIG, "resource-pack").expect("无法初始化 respack 配置");

    App::new()
        .add_plugins((RespackPlugin::new(store), DefaultPlugins))
        .insert_resource(WinitSettings {
            focused_mode: low_power_update_mode(),
            unfocused_mode: low_power_update_mode(),
        })
        .add_systems(Startup, setup)
        .run();
}

fn low_power_update_mode() -> UpdateMode {
    UpdateMode::Reactive {
        wait: Duration::from_secs(2),
        react_to_device_events: false,
        react_to_user_events: false,
        react_to_window_events: false,
    }
}

fn setup(mut commands: Commands, store: Res<RespackStore>) {
    commands.spawn(Camera2d);
    let text = serde_json::from_slice::<String>(
        &store
            .read("data/test_pack/resource.json")
            .expect("无法读取演示文本资源"),
    )
    .expect("演示文本资源不是字符串 JSON 值");

    commands.spawn_scene(bsn! {
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(24),
        }
        BackgroundColor(Color::srgb(0.04, 0.05, 0.08))
        Children [
            (
                Node { width: px(256), height: px(256) }
                ImageNode { image: "test_pack/a.png" }
            ),
            (
                Text(text)
                TextFont { font_size: px(32) }
                TextColor(Color::WHITE)
            )
        ]
    });
}
