//! O disco de verdade: a pasta pessoal ("Telefone") e o que estiver montado
//! em /run/media/$USER ("Cartão SD", pendrive).

use std::ffi::CString;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use super::{Entry, Location, Storage, file_name_of};
use crate::format::{format_iso_local, local_offset, now};
use crate::names::build_unique_name;
use crate::uri::encode_path;

const PHONE_LABEL: &str = "Telefone";
const SD_LABEL: &str = "Cartão SD";
const CHUNK: usize = 1 << 20;

const OPEN_FAILED: &str = "Nenhum app consegue abrir este arquivo.";
const SHARE_FAILED: &str = "Não foi possível compartilhar.";

/// Comandos que abrem um arquivo no app padrão, na ordem de tentativa.
const OPENERS: &[(&str, &[&str])] = &[("gio", &["open"]), ("xdg-open", &[])];

pub struct DiskStorage {
    home: PathBuf,
    media_base: PathBuf,
    /// Lixeira freedesktop para o que é excluído dentro da pasta pessoal.
    trash: Option<PathBuf>,
}

impl DiskStorage {
    pub fn new(home: PathBuf, media_base: PathBuf, trash: Option<PathBuf>) -> DiskStorage {
        DiskStorage { home, media_base, trash }
    }

    pub fn from_env() -> DiskStorage {
        let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/"));
        let user = std::env::var("USER").unwrap_or_else(|_| file_name_of(&home));
        let data = std::env::var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|_| home.join(".local/share"));
        DiskStorage::new(home, PathBuf::from("/run/media").join(user), Some(data.join("Trash")))
    }

    fn trash_for(&self, path: &Path) -> Option<&Path> {
        self.trash.as_deref().filter(|_| path.starts_with(&self.home))
    }
}

impl Storage for DiskStorage {
    fn locations(&self) -> Vec<Location> {
        let removable = find_removable(&self.media_base);
        let labels = label_removable(&removable);
        let phone = build_location(PHONE_LABEL.to_string(), self.home.clone(), false);
        std::iter::once(phone)
            .chain(removable.into_iter().zip(labels).map(|(path, label)| build_location(label, path, true)))
            .collect()
    }

    fn list(&self, dir: &Path) -> io::Result<Vec<Entry>> {
        let entries: Vec<Entry> = fs::read_dir(dir)?
            .filter_map(Result::ok)
            .filter(|e| !is_hidden_name(&e.file_name().to_string_lossy()))
            .filter_map(|e| read_entry(&e.path()).ok())
            .collect();
        Ok(entries)
    }

    fn stat(&self, path: &Path) -> io::Result<Entry> {
        read_entry(path)
    }

    fn exists(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn create_folder(&self, path: &Path) -> io::Result<()> {
        fs::create_dir(path)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        // fs::rename sobrescreveria um arquivo que já tem o nome novo.
        if self.exists(to) {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        fs::rename(from, to)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        match self.trash_for(path) {
            Some(trash) => move_to_trash(path, trash),
            None => remove_permanently(path),
        }
    }

    fn copy(&self, from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
        copy_recursive(from, to, progress)
    }

    fn move_to(&self, from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
        if self.exists(to) {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        match fs::rename(from, to) {
            Ok(()) => Ok(()),
            // Outro sistema de arquivos (telefone para cartão SD): copia e apaga.
            Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
                copy_recursive(from, to, progress)?;
                remove_permanently(from)
            }
            Err(e) => Err(e),
        }
    }

    fn open(&self, path: &Path) -> Result<(), String> {
        let opened = OPENERS.iter().any(|(cmd, args)| run_quietly(cmd, args, &[path.as_os_str()]));
        opened.then_some(()).ok_or_else(|| OPEN_FAILED.to_string())
    }

    fn share(&self, paths: &[PathBuf]) -> Result<(), String> {
        // Sem um "compartilhar" do sistema no Linux, o mais próximo é anexar
        // num e-mail novo.
        let args: Vec<&std::ffi::OsStr> =
            paths.iter().flat_map(|p| [std::ffi::OsStr::new("--attach"), p.as_os_str()]).collect();
        run_quietly("xdg-email", &[], &args).then_some(()).ok_or_else(|| SHARE_FAILED.to_string())
    }
}

fn run_quietly(cmd: &str, args: &[&str], extra: &[&std::ffi::OsStr]) -> bool {
    Command::new(cmd)
        .args(args)
        .args(extra)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.')
}

fn read_entry(path: &Path) -> io::Result<Entry> {
    // Link quebrado: ainda aparece, com os dados do próprio link.
    let meta = fs::metadata(path).or_else(|_| fs::symlink_metadata(path))?;
    let time = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Ok(match meta.is_dir() {
        true => Entry::new_folder(path, time),
        false => Entry::new_file(path, meta.len(), time),
    })
}

/// Pastas montadas em `base` (cada cartão ou pendrive é uma), em ordem.
pub fn find_removable(base: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(base)
        .map(|dir| {
            dir.filter_map(Result::ok)
                .filter(|e| !is_hidden_name(&e.file_name().to_string_lossy()))
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect::<Vec<PathBuf>>()
        })
        .unwrap_or_default();
    found.sort();
    found
}

/// Um só removível é o "Cartão SD", como no telefone; com vários, cada um
/// leva o nome do volume para dar para diferenciar.
pub fn label_removable(paths: &[PathBuf]) -> Vec<String> {
    match paths.len() {
        1 => vec![SD_LABEL.to_string()],
        _ => paths.iter().map(|p| file_name_of(p)).collect(),
    }
}

fn build_location(label: String, path: PathBuf, removable: bool) -> Location {
    let (free, total) = disk_space(&path);
    Location { label, path, free, total, removable }
}

/// (livre para o usuário, total) do sistema de arquivos de `path`, em bytes.
pub fn disk_space(path: &Path) -> (u64, u64) {
    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return (0, 0);
    };
    // SAFETY: `statvfs` é uma struct C simples (zero é válido); o caminho
    // termina em NUL e os dois ponteiros valem durante a chamada.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut st) };
    if rc != 0 {
        return (0, 0);
    }
    let unit = st.f_frsize as u64;
    (st.f_bavail as u64 * unit, st.f_blocks as u64 * unit)
}

pub fn copy_recursive(from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    let file_type = meta.file_type();
    if file_type.is_symlink() {
        return std::os::unix::fs::symlink(fs::read_link(from)?, to);
    }
    if file_type.is_dir() {
        return copy_folder(from, to, progress);
    }
    copy_file(from, to, &meta, progress)
}

fn copy_folder(from: &Path, to: &Path, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
    fs::create_dir(to)?;
    for child in fs::read_dir(from)? {
        let child = child?;
        copy_recursive(&child.path(), &to.join(child.file_name()), progress)?;
    }
    Ok(())
}

/// Copia em pedaços para a barra de progresso andar também em arquivo grande.
fn copy_file(from: &Path, to: &Path, meta: &fs::Metadata, progress: &mut dyn FnMut(u64)) -> io::Result<()> {
    let mut src = fs::File::open(from)?;
    let mut dst = fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = read_chunk(&mut src, &mut buf)?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n])?;
        progress(n as u64);
    }
    dst.flush()?;
    fs::set_permissions(to, meta.permissions())
}

fn read_chunk(src: &mut fs::File, buf: &mut [u8]) -> io::Result<usize> {
    loop {
        match src.read(buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => return other,
        }
    }
}

fn remove_permanently(path: &Path) -> io::Result<()> {
    // symlink_metadata: um link para pasta é apagado como link, sem seguir.
    match fs::symlink_metadata(path)?.is_dir() {
        true => fs::remove_dir_all(path),
        false => fs::remove_file(path),
    }
}

/// Move para a lixeira freedesktop (files/ + info/*.trashinfo), para o item
/// poder ser recuperado por outro gerenciador de arquivos.
fn move_to_trash(path: &Path, trash: &Path) -> io::Result<()> {
    let files = trash.join("files");
    let info = trash.join("info");
    fs::create_dir_all(&files)?;
    fs::create_dir_all(&info)?;
    let is_folder = fs::symlink_metadata(path)?.is_dir();
    let name = build_unique_name(&file_name_of(path), is_folder, |n| {
        files.join(n).exists() || info.join(format!("{n}.trashinfo")).exists()
    });
    let info_file = info.join(format!("{name}.trashinfo"));
    let when = now();
    fs::write(&info_file, build_trash_info(path, when, local_offset(when)))?;
    fs::rename(path, files.join(&name)).inspect_err(|_| {
        let _ = fs::remove_file(&info_file);
    })
}

pub fn build_trash_info(path: &Path, secs: i64, offset: i64) -> String {
    format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        encode_path(&path.to_string_lossy()),
        format_iso_local(secs, offset)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::FileKind;
    use crate::test_support::TempDir;

    fn storage_in(tmp: &TempDir) -> DiskStorage {
        DiskStorage::new(tmp.path().join("home"), tmp.path().join("media"), None)
    }

    fn names(mut entries: Vec<Entry>) -> Vec<String> {
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        entries.into_iter().map(|e| e.name).collect()
    }

    #[test]
    fn list_mostra_pastas_e_arquivos_without_os_ocultos() {
        let tmp = TempDir::new();
        tmp.mkdir("home/Documentos");
        tmp.write("home/foto.jpg", b"12345");
        tmp.write("home/.oculto", b"x");
        tmp.mkdir("home/.config");

        let entries = storage_in(&tmp).list(&tmp.path().join("home")).unwrap();
        assert_eq!(names(entries.clone()), ["Documentos", "foto.jpg"]);

        let foto = entries.iter().find(|e| e.name == "foto.jpg").unwrap();
        assert_eq!((foto.is_folder, foto.size, foto.kind), (false, 5, FileKind::Image));
        let docs = entries.iter().find(|e| e.name == "Documentos").unwrap();
        assert_eq!((docs.is_folder, docs.kind), (true, FileKind::Folder));
        assert!(docs.time > 0);
    }

    #[test]
    fn list_de_pasta_que_nao_existe_falha() {
        let tmp = TempDir::new();
        assert!(storage_in(&tmp).list(&tmp.path().join("nada")).is_err());
    }

    #[test]
    fn copy_recursivo_copia_a_arvore_e_conta_os_bytes() {
        let tmp = TempDir::new();
        tmp.write("home/Fotos/a.jpg", b"aaaa");
        tmp.write("home/Fotos/Viagem/b.jpg", b"bb");
        tmp.mkdir("home/Fotos/Vazia");
        let storage = storage_in(&tmp);
        let mut copied = 0;

        storage.copy(&tmp.path().join("home/Fotos"), &tmp.path().join("home/Cópia"), &mut |n| copied += n).unwrap();

        assert_eq!(fs::read(tmp.path().join("home/Cópia/a.jpg")).unwrap(), b"aaaa");
        assert_eq!(fs::read(tmp.path().join("home/Cópia/Viagem/b.jpg")).unwrap(), b"bb");
        assert!(tmp.path().join("home/Cópia/Vazia").is_dir());
        assert!(tmp.path().join("home/Fotos/a.jpg").exists(), "a origem continua lá");
        assert_eq!(copied, 6);
    }

    #[test]
    fn copy_nao_sobrescreve_destino() {
        let tmp = TempDir::new();
        let a = tmp.write("home/a.txt", b"novo");
        let b = tmp.write("home/b.txt", b"antigo");
        assert!(storage_in(&tmp).copy(&a, &b, &mut |_| {}).is_err());
        assert_eq!(fs::read(&b).unwrap(), b"antigo");
    }

    #[test]
    fn move_recursivo_leva_a_arvore_inteira() {
        let tmp = TempDir::new();
        tmp.write("home/Fotos/a.jpg", b"aaaa");
        tmp.write("home/Fotos/Viagem/b.jpg", b"bb");
        let dest = tmp.mkdir("home/Documentos");
        let storage = storage_in(&tmp);

        storage.move_to(&tmp.path().join("home/Fotos"), &dest.join("Fotos"), &mut |_| {}).unwrap();

        assert!(!tmp.path().join("home/Fotos").exists());
        assert_eq!(fs::read(dest.join("Fotos/Viagem/b.jpg")).unwrap(), b"bb");
    }

    #[test]
    fn rename_nao_sobrescreve() {
        let tmp = TempDir::new();
        let a = tmp.write("home/a.txt", b"a");
        let b = tmp.write("home/b.txt", b"b");
        let storage = storage_in(&tmp);
        assert!(storage.rename(&a, &b).is_err());
        storage.rename(&a, &tmp.path().join("home/c.txt")).unwrap();
        assert!(tmp.path().join("home/c.txt").exists() && !a.exists());
    }

    #[test]
    fn remove_without_lixeira_apaga_de_vez() {
        let tmp = TempDir::new();
        tmp.write("home/Pasta/dentro.txt", b"x");
        let file = tmp.write("home/solto.txt", b"x");
        let storage = storage_in(&tmp);
        storage.remove(&tmp.path().join("home/Pasta")).unwrap();
        storage.remove(&file).unwrap();
        assert!(!tmp.path().join("home/Pasta").exists() && !file.exists());
    }

    #[test]
    fn remove_na_pasta_pessoal_vai_para_a_lixeira() {
        let tmp = TempDir::new();
        let file = tmp.write("home/nota.txt", b"x");
        tmp.write("trash/files/nota.txt", b"de antes");
        let storage = DiskStorage::new(tmp.path().join("home"), tmp.path().join("media"), Some(tmp.path().join("trash")));

        storage.remove(&file).unwrap();

        assert!(!file.exists());
        assert_eq!(fs::read(tmp.path().join("trash/files/nota (2).txt")).unwrap(), b"x");
        let info = fs::read_to_string(tmp.path().join("trash/info/nota (2).txt.trashinfo")).unwrap();
        assert!(info.starts_with("[Trash Info]\nPath="));
        assert!(info.contains("/home/nota.txt\n"));
    }

    #[test]
    fn remove_fora_da_pasta_pessoal_apaga_de_vez_mesmo_with_lixeira() {
        let tmp = TempDir::new();
        let file = tmp.write("media/SD/x.txt", b"x");
        let storage = DiskStorage::new(tmp.path().join("home"), tmp.path().join("media"), Some(tmp.path().join("trash")));
        storage.remove(&file).unwrap();
        assert!(!file.exists());
        assert!(!tmp.path().join("trash/files/x.txt").exists());
    }

    #[test]
    fn build_trash_info_no_formato_freedesktop() {
        let info = build_trash_info(Path::new("/home/ana/Relatório 1.txt"), 1_710_252_000, 0);
        assert_eq!(info, "[Trash Info]\nPath=/home/ana/Relat%C3%B3rio%201.txt\nDeletionDate=2024-03-12T14:00:00\n");
    }

    #[test]
    fn find_removable_lista_as_pastas_montadas_em_ordem() {
        let tmp = TempDir::new();
        tmp.mkdir("media/USB");
        tmp.mkdir("media/SDCARD");
        tmp.mkdir("media/.oculta");
        tmp.write("media/arquivo", b"x");
        let found = find_removable(&tmp.path().join("media"));
        assert_eq!(found, vec![tmp.path().join("media/SDCARD"), tmp.path().join("media/USB")]);
        assert!(find_removable(&tmp.path().join("nao-existe")).is_empty());
    }

    #[test]
    fn label_removable_um_e_cartao_sd_varios_usam_o_volume() {
        assert_eq!(label_removable(&[PathBuf::from("/m/SDCARD")]), ["Cartão SD"]);
        assert_eq!(label_removable(&[PathBuf::from("/m/SDCARD"), PathBuf::from("/m/USB")]), ["SDCARD", "USB"]);
        assert!(label_removable(&[]).is_empty());
    }

    #[test]
    fn locations_comeca_pelo_telefone() {
        let tmp = TempDir::new();
        tmp.mkdir("home");
        tmp.mkdir("media/SDCARD");
        let locations = storage_in(&tmp).locations();
        let labels: Vec<&str> = locations.iter().map(|l| l.label.as_str()).collect();
        assert_eq!(labels, ["Telefone", "Cartão SD"]);
        assert!(locations[1].removable && !locations[0].removable);
    }

    #[test]
    fn disk_space_da_pasta_temporaria() {
        let tmp = TempDir::new();
        let (free, total) = disk_space(tmp.path());
        assert!(total > 0 && free <= total);
    }
}
