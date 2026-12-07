//! Apoio dos testes: uma pasta temporária própria, apagada ao sair do escopo.
//! Fica sem a crate `tempfile` para não trazer dependência só para teste.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let path = std::env::temp_dir().join(format!("mosaic-files-test-{}-{n}-{nanos}", std::process::id()));
        fs::create_dir_all(&path).expect("criar a pasta temporária");
        TempDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Cria um arquivo (e as pastas do caminho) com o conteúdo dado.
    pub fn write(&self, rel: &str, contents: &[u8]) -> PathBuf {
        let path = self.0.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("criar as pastas do arquivo");
        }
        fs::write(&path, contents).expect("gravar o arquivo de teste");
        path
    }

    pub fn mkdir(&self, rel: &str) -> PathBuf {
        let path = self.0.join(rel);
        fs::create_dir_all(&path).expect("criar a pasta de teste");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
