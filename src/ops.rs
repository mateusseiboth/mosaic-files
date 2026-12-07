//! As operações do app sobre qualquer `Storage`: criar pasta, renomear,
//! copiar e mover com progresso, excluir, medir uma pasta e localizar.
//! As regras (nome livre, pasta dentro dela mesma) ficam aqui, uma vez só,
//! e valem igual para o disco e para o modo demo.

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

use crate::names::{NEW_FOLDER_NAME, NameError, build_unique_name, validate_name};
use crate::sort::{SortKey, fold_text, sort_entries};
use crate::storage::{Entry, Storage, file_name_of};

/// Proteção contra link simbólico que aponta para uma pasta acima.
const MAX_DEPTH: usize = 32;
pub const MAX_RESULTS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transfer {
    Copy,
    Move,
}

impl Transfer {
    /// O modo como a tela guarda ("copiar", "mover").
    pub fn parse(mode: &str) -> Option<Transfer> {
        match mode {
            "copiar" => Some(Transfer::Copy),
            "mover" => Some(Transfer::Move),
            _ => None,
        }
    }

    fn verb(self) -> &'static str {
        match self {
            Transfer::Copy => "copiando",
            Transfer::Move => "movendo",
        }
    }

    fn apply(self, storage: &dyn Storage, from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
        match self {
            Transfer::Copy => storage.copy(from, to, progress),
            Transfer::Move => storage.move_to(from, to, progress),
        }
    }

    /// Mover para a pasta onde o item já está não faz nada.
    fn is_noop(self, source: &Path, dest: &Path) -> bool {
        self == Transfer::Move && source.parent() == Some(dest)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpProgress {
    pub done: u64,
    pub total: u64,
    /// "copiando foto.jpg"
    pub text: String,
}

impl OpProgress {
    pub fn fraction(&self) -> f64 {
        match self.total {
            0 => 1.0,
            total => self.done as f64 / total as f64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpError {
    IntoItself(Transfer),
    Failed(Transfer, String),
    Delete(String),
    Name(NameError),
    Create,
    Rename,
}

impl OpError {
    pub fn message(&self) -> String {
        match self {
            OpError::IntoItself(Transfer::Copy) => "Não é possível copiar uma pasta para dentro dela mesma.".into(),
            OpError::IntoItself(Transfer::Move) => "Não é possível mover uma pasta para dentro dela mesma.".into(),
            OpError::Failed(Transfer::Copy, name) => format!("Não foi possível copiar {name}."),
            OpError::Failed(Transfer::Move, name) => format!("Não foi possível mover {name}."),
            OpError::Delete(name) => format!("Não foi possível excluir {name}."),
            OpError::Name(error) => error.message().into(),
            OpError::Create => "Não foi possível criar a pasta.".into(),
            OpError::Rename => "Não foi possível renomear.".into(),
        }
    }
}

/// Valida o nome digitado e confere se está livre em `dir`. `current` é o
/// nome atual de quem está sendo renomeado (manter o mesmo nome vale).
pub fn check_new_name(storage: &dyn Storage, dir: &Path, name: &str, current: Option<&str>) -> Result<String, NameError> {
    let name = validate_name(name)?;
    if current == Some(name.as_str()) {
        return Ok(name);
    }
    match storage.exists(&dir.join(&name)) {
        true => Err(NameError::Taken),
        false => Ok(name),
    }
}

/// "Nova pasta", ou "Nova pasta (2)" se já houver uma.
pub fn suggest_folder_name(storage: &dyn Storage, dir: &Path) -> String {
    build_unique_name(NEW_FOLDER_NAME, true, |n| storage.exists(&dir.join(n)))
}

pub fn create_folder(storage: &dyn Storage, dir: &Path, name: &str) -> Result<PathBuf, OpError> {
    let name = check_new_name(storage, dir, name, None).map_err(OpError::Name)?;
    let path = dir.join(name);
    storage.create_folder(&path).map_err(|_| OpError::Create)?;
    Ok(path)
}

pub fn rename_item(storage: &dyn Storage, path: &Path, name: &str) -> Result<PathBuf, OpError> {
    let current = file_name_of(path);
    let dir = path.parent().ok_or(OpError::Rename)?;
    let name = check_new_name(storage, dir, name, Some(current.as_str())).map_err(OpError::Name)?;
    if name == current {
        return Ok(path.to_path_buf());
    }
    let target = dir.join(&name);
    storage.rename(path, &target).map_err(|_| OpError::Rename)?;
    Ok(target)
}

/// Onde um item está dentro do total da operação, para a barra de progresso.
#[derive(Clone, Copy)]
struct Span {
    done: u64,
    size: u64,
    total: u64,
}

/// Copia ou move `sources` para dentro de `dest`. Nome repetido no destino
/// ganha número ("foto (2).jpg"), como no telefone; nada é sobrescrito.
pub fn transfer_items(
    storage: &dyn Storage,
    transfer: Transfer,
    sources: &[PathBuf],
    dest: &Path,
    report: &mut dyn FnMut(&OpProgress),
) -> Result<(), OpError> {
    if sources.iter().any(|source| dest.starts_with(source)) {
        return Err(OpError::IntoItself(transfer));
    }
    let sizes: Vec<u64> = sources.iter().map(|s| measure(storage, s).bytes).collect();
    let total: u64 = sizes.iter().sum();
    let mut done = 0;
    for (source, size) in sources.iter().zip(sizes) {
        transfer_one(storage, transfer, source, dest, Span { done, size, total }, report)?;
        done += size;
    }
    report(&OpProgress { done: total, total, text: String::new() });
    Ok(())
}

fn transfer_one(
    storage: &dyn Storage,
    transfer: Transfer,
    source: &Path,
    dest: &Path,
    span: Span,
    report: &mut dyn FnMut(&OpProgress),
) -> Result<(), OpError> {
    if transfer.is_noop(source, dest) {
        return Ok(());
    }
    let name = file_name_of(source);
    let failed = || OpError::Failed(transfer, name.clone());
    let entry = storage.stat(source).map_err(|_| failed())?;
    let target = dest.join(build_unique_name(&entry.name, entry.is_folder, |n| storage.exists(&dest.join(n))));
    let text = format!("{} {name}", transfer.verb());
    report(&OpProgress { done: span.done, total: span.total, text: text.clone() });
    let mut moved = 0u64;
    let mut on_bytes = |n: u64| {
        moved = (moved + n).min(span.size);
        report(&OpProgress { done: span.done + moved, total: span.total, text: text.clone() });
    };
    transfer.apply(storage, source, &target, &mut on_bytes).map_err(|_| failed())
}

pub fn delete_items(storage: &dyn Storage, sources: &[PathBuf], report: &mut dyn FnMut(&OpProgress)) -> Result<(), OpError> {
    let total = sources.len() as u64;
    for (i, source) in sources.iter().enumerate() {
        let name = file_name_of(source);
        report(&OpProgress { done: i as u64, total, text: format!("excluindo {name}") });
        storage.remove(source).map_err(|_| OpError::Delete(name))?;
    }
    report(&OpProgress { done: total, total, text: String::new() });
    Ok(())
}

/// Tamanho de um item; numa pasta, a soma de tudo dentro e quantas pastas e
/// arquivos ela tem (em todos os níveis).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Measure {
    pub bytes: u64,
    pub folders: u64,
    pub files: u64,
}

impl Measure {
    fn add(self, other: Measure) -> Measure {
        Measure { bytes: self.bytes + other.bytes, folders: self.folders + other.folders, files: self.files + other.files }
    }
}

pub fn measure(storage: &dyn Storage, path: &Path) -> Measure {
    match storage.stat(path) {
        Ok(entry) if !entry.is_folder => Measure { bytes: entry.size, ..Measure::default() },
        Ok(_) => measure_folder(storage, path, 0),
        Err(_) => Measure::default(),
    }
}

fn measure_folder(storage: &dyn Storage, dir: &Path, depth: usize) -> Measure {
    if depth >= MAX_DEPTH {
        return Measure::default();
    }
    storage
        .list(dir)
        .unwrap_or_default()
        .iter()
        .fold(Measure::default(), |acc, entry| acc.add(measure_child(storage, entry, depth)))
}

fn measure_child(storage: &dyn Storage, entry: &Entry, depth: usize) -> Measure {
    match entry.is_folder {
        true => Measure { folders: 1, ..Measure::default() }.add(measure_folder(storage, &entry.path, depth + 1)),
        false => Measure { bytes: entry.size, files: 1, ..Measure::default() },
    }
}

/// "localizar": itens cujo nome contém o texto, sem diferenciar maiúsculas
/// e acentos, em `root` e nas subpastas (as mais rasas primeiro).
pub fn find_entries(storage: &dyn Storage, root: &Path, query: &str, limit: usize) -> Vec<Entry> {
    let needle = fold_text(query.trim());
    if needle.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut pending = VecDeque::from([(root.to_path_buf(), 0usize)]);
    while let Some((dir, depth)) = pending.pop_front() {
        for entry in storage.list(&dir).unwrap_or_default() {
            if found.len() >= limit {
                return found;
            }
            if entry.is_folder && depth + 1 < MAX_DEPTH {
                pending.push_back((entry.path.clone(), depth + 1));
            }
            if fold_text(&entry.name).contains(&needle) {
                found.push(entry);
            }
        }
    }
    sort_entries(&mut found, SortKey::Name);
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::demo::DemoStorage;
    use crate::storage::disk::DiskStorage;
    use crate::test_support::TempDir;
    use std::fs;

    fn disk(tmp: &TempDir) -> DiskStorage {
        DiskStorage::new(tmp.path().join("home"), tmp.path().join("media"), None)
    }

    fn demo_path(rel: &str) -> PathBuf {
        Path::new("/demo").join(rel)
    }

    #[test]
    fn create_folder_e_sugestao_de_nome() {
        let tmp = TempDir::new();
        let home = tmp.mkdir("home");
        let storage = disk(&tmp);

        assert_eq!(suggest_folder_name(&storage, &home), "Nova pasta");
        let created = create_folder(&storage, &home, "Nova pasta").unwrap();
        assert!(created.is_dir());
        assert_eq!(suggest_folder_name(&storage, &home), "Nova pasta (2)");
    }

    #[test]
    fn create_folder_recusa_nome_repetido_ou_invalido() {
        let tmp = TempDir::new();
        let home = tmp.mkdir("home");
        tmp.mkdir("home/Fotos");
        let storage = disk(&tmp);
        assert_eq!(create_folder(&storage, &home, "Fotos"), Err(OpError::Name(NameError::Taken)));
        assert_eq!(create_folder(&storage, &home, "a/b"), Err(OpError::Name(NameError::Forbidden)));
    }

    #[test]
    fn rename_item_troca_o_nome_e_aceita_o_mesmo() {
        let tmp = TempDir::new();
        let file = tmp.write("home/rascunho.txt", b"x");
        tmp.write("home/final.txt", b"y");
        let storage = disk(&tmp);

        assert_eq!(rename_item(&storage, &file, "rascunho.txt"), Ok(file.clone()));
        assert_eq!(rename_item(&storage, &file, "final.txt"), Err(OpError::Name(NameError::Taken)));
        let renamed = rename_item(&storage, &file, "  versão 2.txt ").unwrap();
        assert_eq!(renamed, tmp.path().join("home/versão 2.txt"));
        assert!(renamed.exists() && !file.exists());
    }

    #[test]
    fn transfer_copy_na_mesma_pasta_cria_copia_numerada() {
        let tmp = TempDir::new();
        let home = tmp.mkdir("home");
        let file = tmp.write("home/foto.jpg", b"jpg");
        let storage = disk(&tmp);
        transfer_items(&storage, Transfer::Copy, &[file], &home, &mut |_| {}).unwrap();
        assert_eq!(fs::read(home.join("foto (2).jpg")).unwrap(), b"jpg");
    }

    #[test]
    fn transfer_copy_pasta_recursiva_with_progresso_ate_o_fim() {
        let tmp = TempDir::new();
        tmp.write("home/Fotos/a.jpg", &[1; 3000]);
        tmp.write("home/Fotos/Viagem/b.jpg", &[2; 1000]);
        let dest = tmp.mkdir("home/Backup");
        let storage = disk(&tmp);
        let mut seen: Vec<OpProgress> = Vec::new();

        transfer_items(&storage, Transfer::Copy, &[tmp.path().join("home/Fotos")], &dest, &mut |p| seen.push(p.clone())).unwrap();

        assert_eq!(fs::read(dest.join("Fotos/Viagem/b.jpg")).unwrap(), vec![2; 1000]);
        assert!(tmp.path().join("home/Fotos/a.jpg").exists());
        let last = seen.last().unwrap();
        assert_eq!((last.done, last.total), (4000, 4000));
        assert!(seen.windows(2).all(|w| w[0].done <= w[1].done), "o progresso só anda para frente");
        assert!(seen.iter().any(|p| p.text == "copiando Fotos"));
    }

    #[test]
    fn transfer_move_pasta_recursiva_with_nome_repetido_no_destino() {
        let tmp = TempDir::new();
        tmp.write("home/Fotos/a.jpg", b"a");
        tmp.write("home/Fotos/Viagem/b.jpg", b"b");
        tmp.mkdir("home/Backup/Fotos");
        let dest = tmp.path().join("home/Backup");
        let storage = disk(&tmp);

        transfer_items(&storage, Transfer::Move, &[tmp.path().join("home/Fotos")], &dest, &mut |_| {}).unwrap();

        assert!(!tmp.path().join("home/Fotos").exists());
        assert_eq!(fs::read(dest.join("Fotos (2)/Viagem/b.jpg")).unwrap(), b"b");
        assert!(dest.join("Fotos").is_dir(), "a pasta que já estava lá fica intacta");
    }

    #[test]
    fn transfer_move_para_a_mesma_pasta_nao_faz_nada() {
        let tmp = TempDir::new();
        let home = tmp.mkdir("home");
        let file = tmp.write("home/nota.txt", b"x");
        let storage = disk(&tmp);
        transfer_items(&storage, Transfer::Move, &[file.clone()], &home, &mut |_| {}).unwrap();
        assert!(file.exists());
        assert!(!home.join("nota (2).txt").exists());
    }

    #[test]
    fn pasta_para_dentro_dela_mesma_e_recusada() {
        let tmp = TempDir::new();
        let pasta = tmp.mkdir("home/Pasta");
        let dentro = tmp.mkdir("home/Pasta/Dentro");
        let storage = disk(&tmp);
        let moved = transfer_items(&storage, Transfer::Move, &[pasta.clone()], &dentro, &mut |_| {});
        assert_eq!(moved, Err(OpError::IntoItself(Transfer::Move)));
        let copied = transfer_items(&storage, Transfer::Copy, &[pasta.clone()], &pasta, &mut |_| {});
        assert_eq!(copied, Err(OpError::IntoItself(Transfer::Copy)));
        assert!(dentro.is_dir());
    }

    #[test]
    fn delete_items_apaga_todos_e_avisa_o_progresso() {
        let tmp = TempDir::new();
        let a = tmp.write("home/a.txt", b"a");
        let b = tmp.mkdir("home/B");
        tmp.write("home/B/c.txt", b"c");
        let storage = disk(&tmp);
        let mut last = None;
        delete_items(&storage, &[a.clone(), b.clone()], &mut |p| last = Some(p.clone())).unwrap();
        assert!(!a.exists() && !b.exists());
        assert_eq!(last.map(|p| (p.done, p.total)), Some((2, 2)));
    }

    #[test]
    fn delete_items_para_no_primeiro_erro() {
        let tmp = TempDir::new();
        let storage = disk(&tmp);
        let missing = tmp.path().join("home/sumiu.txt");
        let result = delete_items(&storage, &[missing], &mut |_| {});
        assert_eq!(result, Err(OpError::Delete("sumiu.txt".into())));
    }

    #[test]
    fn measure_soma_a_arvore() {
        let storage = DemoStorage::with_sample_tree();
        let docs = measure(&storage, &demo_path("telefone/Documentos"));
        assert_eq!((docs.folders, docs.files), (1, 6));
        let file = measure(&storage, &demo_path("telefone/Documentos/Notas.txt"));
        assert_eq!(file, Measure { bytes: 1_200, folders: 0, files: 0 });
    }

    #[test]
    fn find_entries_ignora_acento_e_maiuscula() {
        let storage = DemoStorage::with_sample_tree();
        let found = find_entries(&storage, &demo_path("telefone"), "RELATORIO", MAX_RESULTS);
        let names: Vec<&str> = found.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Relatório anual.pdf"]);
    }

    #[test]
    fn find_entries_acha_pastas_e_respeita_o_limite() {
        let storage = DemoStorage::with_sample_tree();
        let found = find_entries(&storage, &demo_path("telefone"), "captura", MAX_RESULTS);
        let names: Vec<&str> = found.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Capturas de tela", "Captura 01.png", "Captura 02.png"]);
        assert_eq!(find_entries(&storage, &demo_path("telefone"), "a", 2).len(), 2);
    }

    #[test]
    fn find_entries_with_texto_vazio_nao_procura() {
        let storage = DemoStorage::with_sample_tree();
        assert!(find_entries(&storage, &demo_path("telefone"), "   ", MAX_RESULTS).is_empty());
    }

    #[test]
    fn fracao_do_progresso() {
        assert_eq!(OpProgress { done: 1, total: 4, text: String::new() }.fraction(), 0.25);
        assert_eq!(OpProgress { done: 0, total: 0, text: String::new() }.fraction(), 1.0);
    }

    #[test]
    fn parse_do_modo_da_tela() {
        assert_eq!(Transfer::parse("copiar"), Some(Transfer::Copy));
        assert_eq!(Transfer::parse("mover"), Some(Transfer::Move));
        assert_eq!(Transfer::parse(""), None);
    }

    #[test]
    fn mensagens_de_erro_without_travessao() {
        let errors = [
            OpError::IntoItself(Transfer::Copy),
            OpError::IntoItself(Transfer::Move),
            OpError::Failed(Transfer::Copy, "a".into()),
            OpError::Failed(Transfer::Move, "a".into()),
            OpError::Delete("a".into()),
            OpError::Create,
            OpError::Rename,
        ];
        assert!(errors.iter().all(|e| !e.message().contains('—')));
    }
}
