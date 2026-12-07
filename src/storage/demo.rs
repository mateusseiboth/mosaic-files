//! Modo demo (MOSAIC_FILES_DEMO=1): uma árvore inventada em memória. Nada é
//! lido nem gravado no disco; copiar, mover, renomear e excluir mexem só
//! nesta árvore e somem ao fechar o app.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use super::{Entry, Location, Storage};
use crate::format::now;

pub const DEMO_PHONE: &str = "/demo/telefone";
pub const DEMO_SD: &str = "/demo/cartao-sd";

const DEMO_OPEN: &str = "No modo de demonstração os arquivos não abrem.";
const DEMO_SHARE: &str = "No modo de demonstração não dá para compartilhar.";

const GB: u64 = 1024 * 1024 * 1024;
const MB: u64 = 1024 * 1024;
const KB: u64 = 1024;
const DAY: i64 = 86_400;
/// Data fixa para as capturas de tela não mudarem: 06/12/2024 12:00 UTC.
const BASE_TIME: i64 = 1_733_486_400;

/// (caminho a partir de /demo, dias atrás)
const SAMPLE_FOLDERS: &[(&str, i64)] = &[
    ("telefone/Documentos", 3),
    ("telefone/Documentos/Trabalho", 10),
    ("telefone/Downloads", 1),
    ("telefone/Imagens", 2),
    ("telefone/Imagens/Capturas de tela", 2),
    ("telefone/Músicas", 40),
    ("telefone/Músicas/Clássicos", 90),
    ("telefone/Vídeos", 20),
    ("cartao-sd/DCIM", 5),
    ("cartao-sd/DCIM/Câmera", 5),
    ("cartao-sd/Backup", 60),
];

/// (caminho a partir de /demo, tamanho, dias atrás)
const SAMPLE_FILES: &[(&str, u64, i64)] = &[
    ("telefone/Leia-me.txt", 3 * KB, 120),
    ("telefone/Documentos/Relatório anual.pdf", 2_516_582, 3),
    ("telefone/Documentos/Orçamento 2025.xlsx", 48 * KB, 4),
    ("telefone/Documentos/Notas.txt", 1_200, 8),
    ("telefone/Documentos/Currículo.docx", 210 * KB, 30),
    ("telefone/Documentos/Trabalho/Apresentação.pptx", 6 * MB, 10),
    ("telefone/Documentos/Trabalho/Contrato.pdf", 820 * KB, 12),
    ("telefone/Downloads/manual-do-roteador.pdf", 3 * MB, 1),
    ("telefone/Downloads/mapas-offline.zip", 145 * MB, 6),
    ("telefone/Imagens/praia.jpg", 3_355_443, 2),
    ("telefone/Imagens/aniversário.jpg", 2_831_155, 15),
    ("telefone/Imagens/Capturas de tela/Captura 01.png", 640 * KB, 2),
    ("telefone/Imagens/Capturas de tela/Captura 02.png", 702 * KB, 3),
    ("telefone/Músicas/Clássicos/Primavera.mp3", 8 * MB, 90),
    ("telefone/Músicas/Clássicos/Noturno.flac", 31 * MB, 90),
    ("telefone/Músicas/gravação de voz.m4a", 1_887_436, 40),
    ("telefone/Vídeos/férias.mp4", 512 * MB, 20),
    ("cartao-sd/DCIM/Câmera/IMG_0001.jpg", 4 * MB, 5),
    ("cartao-sd/DCIM/Câmera/IMG_0002.jpg", 3_879_731, 5),
    ("cartao-sd/DCIM/Câmera/VID_0003.mp4", 96 * MB, 6),
    ("cartao-sd/Backup/contatos.vcf", 36 * KB, 60),
];

#[derive(Debug, Clone, Copy)]
struct DemoNode {
    is_folder: bool,
    size: u64,
    time: i64,
}

const FOLDER: DemoNode = DemoNode { is_folder: true, size: 0, time: BASE_TIME };

pub struct DemoStorage {
    nodes: Mutex<BTreeMap<PathBuf, DemoNode>>,
    locations: Vec<Location>,
}

fn not_found() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}

fn already_exists() -> io::Error {
    io::Error::from(io::ErrorKind::AlreadyExists)
}

/// O caminho equivalente de `path` (que está em `from`) dentro de `to`.
fn rebase(path: &Path, from: &Path, to: &Path) -> PathBuf {
    match path.strip_prefix(from) {
        Ok(rest) if !rest.as_os_str().is_empty() => to.join(rest),
        _ => to.to_path_buf(),
    }
}

fn to_entry(path: &Path, node: &DemoNode) -> Entry {
    match node.is_folder {
        true => Entry::new_folder(path, node.time),
        false => Entry::new_file(path, node.size, node.time),
    }
}

impl DemoStorage {
    pub fn new(locations: Vec<Location>) -> DemoStorage {
        let nodes: BTreeMap<PathBuf, DemoNode> = locations.iter().map(|l| (l.path.clone(), FOLDER)).collect();
        DemoStorage { nodes: Mutex::new(nodes), locations }
    }

    pub fn with_sample_tree() -> DemoStorage {
        let storage = DemoStorage::new(vec![
            Location { label: "Telefone".into(), path: DEMO_PHONE.into(), free: 13_207_024_435, total: 64 * GB, removable: false },
            Location { label: "Cartão SD".into(), path: DEMO_SD.into(), free: 21_582_211_662, total: 32 * GB, removable: true },
        ]);
        let root = Path::new("/demo");
        for (rel, days) in SAMPLE_FOLDERS {
            storage.add_folder(&root.join(rel), BASE_TIME - days * DAY);
        }
        for (rel, size, days) in SAMPLE_FILES {
            storage.add_file(&root.join(rel), *size, BASE_TIME - days * DAY);
        }
        storage
    }

    pub fn add_folder(&self, path: &Path, time: i64) {
        self.nodes().insert(path.to_path_buf(), DemoNode { is_folder: true, size: 0, time });
    }

    pub fn add_file(&self, path: &Path, size: u64, time: i64) {
        self.nodes().insert(path.to_path_buf(), DemoNode { is_folder: false, size, time });
    }

    fn nodes(&self) -> MutexGuard<'_, BTreeMap<PathBuf, DemoNode>> {
        self.nodes.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Erro se `to` não pode receber um item novo: já existe ou a pasta mãe não existe.
    fn check_free_target(nodes: &BTreeMap<PathBuf, DemoNode>, to: &Path) -> io::Result<()> {
        if nodes.contains_key(to) {
            return Err(already_exists());
        }
        let parent_is_folder = to.parent().and_then(|p| nodes.get(p)).is_some_and(|n| n.is_folder);
        parent_is_folder.then_some(()).ok_or_else(not_found)
    }

    /// O item e tudo dentro dele.
    fn subtree(nodes: &BTreeMap<PathBuf, DemoNode>, root: &Path) -> Vec<(PathBuf, DemoNode)> {
        nodes.iter().filter(|(p, _)| p.starts_with(root)).map(|(p, n)| (p.clone(), *n)).collect()
    }

    /// Copia (ou move) a subárvore e devolve os bytes dos arquivos dela.
    fn transfer(&self, from: &Path, to: &Path, keep_source: bool) -> io::Result<u64> {
        let mut nodes = self.nodes();
        if !nodes.contains_key(from) {
            return Err(not_found());
        }
        if to.starts_with(from) {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        Self::check_free_target(&nodes, to)?;
        let tree = Self::subtree(&nodes, from);
        if !keep_source {
            nodes.retain(|p, _| !p.starts_with(from));
        }
        let bytes: u64 = tree.iter().map(|(_, n)| n.size).sum();
        nodes.extend(tree.into_iter().map(|(p, n)| (rebase(&p, from, to), n)));
        Ok(bytes)
    }
}

impl Storage for DemoStorage {
    fn locations(&self) -> Vec<Location> {
        self.locations.clone()
    }

    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        let nodes = self.nodes();
        if !nodes.get(dir).is_some_and(|n| n.is_folder) {
            return Err(not_found());
        }
        Ok(nodes.iter().filter(|(p, _)| p.parent() == Some(dir)).map(|(p, n)| to_entry(p, n)).collect())
    }

    fn stat(&self, path: &Path) -> io::Result<Entry> {
        self.nodes().get(path).map(|n| to_entry(path, n)).ok_or_else(not_found)
    }

    fn exists(&self, path: &Path) -> bool {
        self.nodes().contains_key(path)
    }

    fn create_folder(&self, path: &Path) -> io::Result<()> {
        let mut nodes = self.nodes();
        Self::check_free_target(&nodes, path)?;
        nodes.insert(path.to_path_buf(), DemoNode { is_folder: true, size: 0, time: now() });
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.transfer(from, to, false).map(|_| ())
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        let mut nodes = self.nodes();
        if !nodes.contains_key(path) {
            return Err(not_found());
        }
        nodes.retain(|p, _| !p.starts_with(path));
        Ok(())
    }

    fn copy(&self, from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
        let bytes = self.transfer(from, to, true)?;
        progress(bytes);
        Ok(())
    }

    fn move_to(&self, from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
        let bytes = self.transfer(from, to, false)?;
        progress(bytes);
        Ok(())
    }

    fn open(&self, _path: &Path) -> Result<(), String> {
        Err(DEMO_OPEN.to_string())
    }

    fn share(&self, _paths: &[PathBuf]) -> Result<(), String> {
        Err(DEMO_SHARE.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> DemoStorage {
        DemoStorage::with_sample_tree()
    }

    fn p(rel: &str) -> PathBuf {
        Path::new("/demo").join(rel)
    }

    fn names(storage: &DemoStorage, rel: &str) -> Vec<String> {
        storage.list(&p(rel)).unwrap().into_iter().map(|e| e.name).collect()
    }

    #[test]
    fn locais_do_demo() {
        let labels: Vec<String> = demo().locations().into_iter().map(|l| l.label).collect();
        assert_eq!(labels, ["Telefone", "Cartão SD"]);
    }

    #[test]
    fn list_mostra_so_os_filhos_diretos() {
        assert_eq!(names(&demo(), "telefone"), ["Documentos", "Downloads", "Imagens", "Leia-me.txt", "Músicas", "Vídeos"]);
    }

    #[test]
    fn list_de_arquivo_ou_caminho_inexistente_falha() {
        let storage = demo();
        assert!(storage.list(&p("telefone/Leia-me.txt")).is_err());
        assert!(storage.list(&p("telefone/Nada")).is_err());
    }

    #[test]
    fn copy_leva_a_subarvore_e_mantem_a_origem() {
        let storage = demo();
        let mut copied = 0;
        storage.copy(&p("telefone/Documentos"), &p("cartao-sd/Documentos"), &mut |n| copied += n).unwrap();
        assert_eq!(names(&storage, "cartao-sd/Documentos/Trabalho"), ["Apresentação.pptx", "Contrato.pdf"]);
        assert!(storage.exists(&p("telefone/Documentos/Notas.txt")));
        assert_eq!(copied, 2_516_582 + 48 * KB + 1_200 + 210 * KB + 6 * MB + 820 * KB);
    }

    #[test]
    fn copy_nao_sobrescreve_nem_entra_em_si_mesma() {
        let storage = demo();
        assert!(storage.copy(&p("telefone/Imagens"), &p("telefone/Documentos"), &mut |_| {}).is_err());
        assert!(storage.copy(&p("telefone/Imagens"), &p("telefone/Imagens/Dentro"), &mut |_| {}).is_err());
    }

    #[test]
    fn rename_move_os_filhos_junto() {
        let storage = demo();
        storage.rename(&p("telefone/Imagens"), &p("telefone/Fotos")).unwrap();
        assert!(!storage.exists(&p("telefone/Imagens")));
        assert!(storage.exists(&p("telefone/Fotos/Capturas de tela/Captura 01.png")));
    }

    #[test]
    fn remove_apaga_a_subarvore_without_tocar_em_nome_parecido() {
        let storage = demo();
        storage.add_folder(&p("telefone/Imagens antigas"), 0);
        storage.remove(&p("telefone/Imagens")).unwrap();
        assert!(!storage.exists(&p("telefone/Imagens/praia.jpg")));
        assert!(storage.exists(&p("telefone/Imagens antigas")));
    }

    #[test]
    fn create_folder_exige_pasta_mae_e_nome_livre() {
        let storage = demo();
        storage.create_folder(&p("telefone/Nova pasta")).unwrap();
        assert!(storage.stat(&p("telefone/Nova pasta")).unwrap().is_folder);
        assert!(storage.create_folder(&p("telefone/Nova pasta")).is_err());
        assert!(storage.create_folder(&p("telefone/Nada/Outra")).is_err());
    }

    #[test]
    fn open_no_demo_avisa_without_travessao() {
        let message = demo().open(&p("telefone/Leia-me.txt")).unwrap_err();
        assert!(!message.contains('—'));
    }
}
