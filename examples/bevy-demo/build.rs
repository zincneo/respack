use std::{env, path::PathBuf};

use respack_archive::pack_from_config;

fn main() {
    println!("cargo:rerun-if-env-changed=PROFILE");
    println!("cargo:rerun-if-changed=respack-config.ron");
    println!("cargo:rerun-if-changed=assets");

    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }

    let project_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let config = project_dir.join("respack-config.ron");

    env::set_current_dir(&project_dir).expect("无法切换到示例项目目录");
    pack_from_config(config).expect("Release 资源归档生成失败");
}
