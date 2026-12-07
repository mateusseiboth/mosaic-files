//! O caminho no título da pasta ("Telefone > Documentos", que a tela mostra
//! em small caps) e o nome grande do cabeçalho.

use std::path::Path;

use crate::storage::{Location, file_name_of};

const SEPARATOR: &str = " > ";
const ELLIPSIS: &str = "…";
/// Acima disso o meio vira "…": ficam o local e as duas últimas pastas.
const MAX_PARTS: usize = 3;
const TAIL_PARTS: usize = 2;

/// O local que contém `path` (o mais específico, se um estiver dentro de outro).
pub fn find_location<'a>(locations: &'a [Location], path: &Path) -> Option<&'a Location> {
    locations
        .iter()
        .filter(|l| path.starts_with(&l.path))
        .max_by_key(|l| l.path.components().count())
}

pub fn build_breadcrumb(root: &Path, root_label: &str, path: &Path) -> String {
    shorten(build_parts(root, root_label, path)).join(SEPARATOR)
}

fn build_parts(root: &Path, root_label: &str, path: &Path) -> Vec<String> {
    let inside = path
        .strip_prefix(root)
        .map(|rest| rest.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>())
        .unwrap_or_default();
    std::iter::once(root_label.to_string()).chain(inside).collect()
}

fn shorten(parts: Vec<String>) -> Vec<String> {
    if parts.len() <= MAX_PARTS {
        return parts;
    }
    let tail = parts[parts.len() - TAIL_PARTS..].to_vec();
    [vec![parts[0].clone(), ELLIPSIS.to_string()], tail].concat()
}

/// Nome do cabeçalho: o do local na raiz dele, senão o da própria pasta.
pub fn build_folder_name(root: &Path, root_label: &str, path: &Path) -> String {
    if path == root {
        return root_label.to_string();
    }
    file_name_of(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const HOME: &str = "/home/ana";

    fn crumb(path: &str) -> String {
        build_breadcrumb(Path::new(HOME), "Telefone", Path::new(path))
    }

    fn location(label: &str, path: &str) -> Location {
        Location { label: label.into(), path: PathBuf::from(path), free: 0, total: 0, removable: false }
    }

    #[test]
    fn raiz_mostra_so_o_local() {
        assert_eq!(crumb("/home/ana"), "Telefone");
    }

    #[test]
    fn subpastas_separadas_por_seta() {
        assert_eq!(crumb("/home/ana/Documentos"), "Telefone > Documentos");
        assert_eq!(crumb("/home/ana/Documentos/Trabalho"), "Telefone > Documentos > Trabalho");
    }

    #[test]
    fn caminho_fundo_abrevia_o_meio() {
        assert_eq!(crumb("/home/ana/a/b/c/d"), "Telefone > … > c > d");
    }

    #[test]
    fn barra_no_fim_nao_cria_parte_vazia() {
        assert_eq!(crumb("/home/ana/Músicas/"), "Telefone > Músicas");
    }

    #[test]
    fn nome_da_pasta_no_cabecalho() {
        let root = Path::new("/run/media/ana/SDCARD");
        assert_eq!(build_folder_name(root, "Cartão SD", root), "Cartão SD");
        assert_eq!(build_folder_name(root, "Cartão SD", &root.join("Músicas")), "Músicas");
    }

    #[test]
    fn find_location_acha_o_local_do_caminho() {
        let locations = [location("Telefone", "/home/ana"), location("Cartão SD", "/run/media/ana/SDCARD")];
        let found = find_location(&locations, Path::new("/run/media/ana/SDCARD/DCIM"));
        assert_eq!(found.map(|l| l.label.as_str()), Some("Cartão SD"));
        assert_eq!(find_location(&locations, Path::new("/etc")), None);
    }

    #[test]
    fn find_location_prefere_o_mais_especifico() {
        let locations = [location("Telefone", "/home/ana"), location("USB", "/home/ana/usb")];
        let found = find_location(&locations, Path::new("/home/ana/usb/fotos"));
        assert_eq!(found.map(|l| l.label.as_str()), Some("USB"));
    }

    #[test]
    fn find_location_nao_confunde_prefixo_de_texto() {
        let locations = [location("Telefone", "/home/ana")];
        assert_eq!(find_location(&locations, Path::new("/home/anabela")), None);
    }
}
