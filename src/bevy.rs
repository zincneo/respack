//! Bevy 资源读取适配。

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use bevy_app::{App, Plugin};
use bevy_asset::{
    AssetApp,
    io::{
        AssetReader, AssetReaderError, AssetSourceBuilder, AssetSourceId, PathStream, Reader,
        VecReader,
    },
};
use bevy_ecs::prelude::Resource;

use crate::{Error, ResourceStore};

/// 可注入 Bevy World 的 respack 字节读写入口。
#[derive(Clone, Resource)]
pub struct RespackStore {
    inner: Arc<ResourceStore>,
}

impl RespackStore {
    /// 从已经内嵌或读取到内存中的 RON 配置创建 Store。
    pub fn from_ron(ron: &str, archive_root: impl AsRef<Path>) -> Result<Self, Error> {
        Ok(Self {
            inner: Arc::new(ResourceStore::from_ron(ron, archive_root)?),
        })
    }

    /// 按完整逻辑路径读取资源字节。
    pub fn read(&self, path: impl AsRef<Path>) -> Result<Vec<u8>, Error> {
        self.inner.read(path)
    }

    /// 按完整逻辑路径写入资源字节。
    pub fn write(&self, path: impl AsRef<Path>, content: &[u8]) -> Result<(), Error> {
        self.inner.write(path, content)
    }
}

/// 将 respack 注册为 Bevy 默认资源源，并插入 [`RespackStore`] 资源。
///
/// 应在 `DefaultPlugins` 之前添加，以便覆盖默认的 `AssetReader`。
pub struct RespackPlugin {
    store: RespackStore,
}

impl RespackPlugin {
    /// 使用已经创建的 [`RespackStore`] 创建插件。
    pub fn new(store: RespackStore) -> Self {
        Self { store }
    }

    /// 使用 RON 配置字符串和资源包根目录创建插件。
    pub fn from_ron(ron: &str, archive_root: impl AsRef<Path>) -> Result<Self, Error> {
        Ok(Self::new(RespackStore::from_ron(ron, archive_root)?))
    }
}

impl Plugin for RespackPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.store.clone());

        let store = self.store.clone();
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || {
                Box::new(RespackAssetReader {
                    store: store.clone(),
                })
            }),
        );
    }
}

struct RespackAssetReader {
    store: RespackStore,
}

impl AssetReader for RespackAssetReader {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        self.store
            .read(asset_path(path))
            .map(VecReader::new)
            .map_err(|error| map_error(path, error))
    }

    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<VecReader, AssetReaderError> {
        let path = meta_path(path);
        self.store
            .read(asset_path(&path))
            .map(VecReader::new)
            .map_err(|error| map_error(&path, error))
    }

    async fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> Result<Box<PathStream>, AssetReaderError> {
        Err(AssetReaderError::NotFound(path.to_path_buf()))
    }

    async fn is_directory<'a>(&'a self, _path: &'a Path) -> Result<bool, AssetReaderError> {
        Ok(false)
    }
}

fn meta_path(path: &Path) -> PathBuf {
    let mut value = path.to_owned();
    let mut extension = path.extension().unwrap_or_default().to_os_string();
    if !extension.is_empty() {
        extension.push(".");
    }
    extension.push("meta");
    value.set_extension(extension);
    value
}

fn asset_path(path: &Path) -> PathBuf {
    Path::new("assets").join(path)
}

fn map_error(path: &Path, error: Error) -> AssetReaderError {
    if matches!(
        &error,
        Error::Read { source, .. } if source.kind() == io::ErrorKind::NotFound
    ) {
        return AssetReaderError::NotFound(path.to_path_buf());
    }

    AssetReaderError::Io(Arc::new(io::Error::other(error.to_string())))
}
