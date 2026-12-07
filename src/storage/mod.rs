//! Onde os arquivos moram. `Storage` é a estratégia: o disco de verdade
//! (`DiskStorage`) ou a árvore inventada do modo demo (`DemoStorage`).
//! `build_storage` é a fábrica que escolhe uma das duas pelo ambiente.

pub mod demo;
pub mod disk;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::kind::{FileKind, classify_file};

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_folder: bool,
    /// Bytes; 0 em pastas (o tamanho delas é medido à parte).
    pub size: u64,
    /// Modificação, segundos Unix.
    pub time: i64,
    pub kind: FileKind,
}

impl Entry {
    pub fn new_file(path: impl Into<PathBuf>, size: u64, time: i64) -> Entry {
        let path = path.into();
        let name = file_name_of(&path);
        let kind = classify_file(&name);
        Entry { name, path, is_folder: false, size, time, kind }
    }

    pub fn new_folder(path: impl Into<PathBuf>, time: i64) -> Entry {
        let path = path.into();
        Entry { name: file_name_of(&path), path, is_folder: true, size: 0, time, kind: FileKind::Folder }
    }
}

pub fn file_name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Um local da tela inicial: o telefone ou um cartão SD.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub label: String,
    pub path: PathBuf,
    pub free: u64,
    pub total: u64,
    pub removable: bool,
}

pub trait Storage: Send + Sync {
    fn locations(&self) -> Vec<Location>;
    /// Itens visíveis da pasta (sem os ocultos), sem ordem definida.
    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>>;
    fn stat(&self, path: &Path) -> io::Result<Entry>;
    fn exists(&self, path: &Path) -> bool;
    fn create_folder(&self, path: &Path) -> io::Result<()>;
    /// Renomeia sem sobrescrever: falha se `to` já existe.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Exclui o item (e tudo dentro, se for pasta).
    fn remove(&self, path: &Path) -> io::Result<()>;
    /// Copia `from` para o caminho novo `to`, recursivo; `progress` recebe os
    /// bytes copiados a cada pedaço.
    fn copy(&self, from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()>;
    fn move_to(&self, from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()>;
    /// Abre no app padrão. Pode demorar: chame fora da thread da tela.
    fn open(&self, path: &Path) -> Result<(), String>;
    fn share(&self, paths: &[PathBuf]) -> Result<(), String>;
}

pub fn is_demo() -> bool {
    std::env::var("MOSAIC_FILES_DEMO").as_deref() == Ok("1")
}

/// Fábrica: a árvore inventada com MOSAIC_FILES_DEMO=1, senão o disco.
pub fn build_storage() -> Arc<dyn Storage> {
    match is_demo() {
        true => Arc::new(demo::DemoStorage::with_sample_tree()),
        false => Arc::new(disk::DiskStorage::from_env()),
    }
}
