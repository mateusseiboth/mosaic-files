//! O que a tela recebe em JSON: a linha de cada item, cada local da tela
//! inicial e a página de propriedades, já com os textos prontos.

use std::path::Path;

use serde::Serialize;

use crate::breadcrumb::{build_breadcrumb, build_folder_name, find_location};
use crate::format::{build_detail, format_count, format_date_time, format_size, format_space};
use crate::kind::FileKind;
use crate::ops::Measure;
use crate::storage::{Entry, Location, file_name_of};

/// Deslocamento do fuso para um instante (o real usa `local_offset`).
pub type OffsetFn<'a> = &'a dyn Fn(i64) -> i64;

#[derive(Debug, Serialize, PartialEq)]
pub struct EntryView {
    pub name: String,
    pub path: String,
    pub kind: FileKind,
    pub icon: &'static str,
    pub is_folder: bool,
    /// "12/03/2024 · 2,4 MB"
    pub detail: String,
    /// Pasta onde o item está ("Telefone > Documentos"); só nos resultados de localizar.
    pub place: String,
}

pub fn build_entry_view(entry: &Entry, offset: OffsetFn, place: String) -> EntryView {
    EntryView {
        name: entry.name.clone(),
        path: entry.path.to_string_lossy().into_owned(),
        kind: entry.kind,
        icon: entry.kind.icon(),
        is_folder: entry.is_folder,
        detail: build_detail(entry.is_folder, entry.size, entry.time, offset(entry.time)),
        place,
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct LocationView {
    pub label: String,
    pub path: String,
    /// "12,3 GB livres de 64 GB"
    pub space: String,
    /// Parte ocupada, de 0 a 1, para a barra fina.
    pub used: f64,
    pub removable: bool,
}

pub fn build_location_view(location: &Location) -> LocationView {
    LocationView {
        label: location.label.clone(),
        path: location.path.to_string_lossy().into_owned(),
        space: format_space(location.free, location.total),
        used: used_fraction(location.free, location.total),
        removable: location.removable,
    }
}

fn used_fraction(free: u64, total: u64) -> f64 {
    match total {
        0 => 0.0,
        total => total.saturating_sub(free) as f64 / total as f64,
    }
}

/// O caminho como o título mostra; fora dos locais conhecidos, o caminho cru.
pub fn describe_path(locations: &[Location], path: &Path) -> String {
    find_location(locations, path)
        .map(|l| build_breadcrumb(&l.path, &l.label, path))
        .unwrap_or_else(|| path.display().to_string())
}

/// O nome grande do cabeçalho da pasta.
pub fn describe_folder_name(locations: &[Location], path: &Path) -> String {
    find_location(locations, path)
        .map(|l| build_folder_name(&l.path, &l.label, path))
        .unwrap_or_else(|| file_name_of(path))
}

#[derive(Debug, Serialize, PartialEq)]
pub struct PropertiesView {
    pub name: String,
    pub kind: &'static str,
    pub place: String,
    pub size: String,
    /// "2 pastas, 12 arquivos"; vazio em arquivos.
    pub contents: String,
    pub modified: String,
}

pub fn build_properties_view(entry: &Entry, measure: Measure, place: String, offset: OffsetFn) -> PropertiesView {
    PropertiesView {
        name: entry.name.clone(),
        kind: entry.kind.label(),
        place,
        size: format_size(measure.bytes),
        contents: build_contents(entry.is_folder, measure),
        modified: format_date_time(entry.time, offset(entry.time)),
    }
}

fn build_contents(is_folder: bool, measure: Measure) -> String {
    if !is_folder {
        return String::new();
    }
    format!("{}, {}", format_count(measure.folders, "pasta", "pastas"), format_count(measure.files, "arquivo", "arquivos"))
}

pub fn to_json<T: Serialize>(value: &T, fallback: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| fallback.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn utc(_secs: i64) -> i64 {
        0
    }
    const UTC: &dyn Fn(i64) -> i64 = &utc;
    const MARCH_12_2024_14H: i64 = 1_710_252_000;

    fn phone() -> Location {
        Location { label: "Telefone".into(), path: PathBuf::from("/home/ana"), free: 13_207_024_435, total: 68_719_476_736, removable: false }
    }

    #[test]
    fn entry_view_traz_icone_e_linha_sutil() {
        let entry = Entry::new_file("/home/ana/Documentos/Relatório.pdf", 2_516_582, MARCH_12_2024_14H);
        let view = build_entry_view(&entry, UTC, String::new());
        assert_eq!(view.icon, "document_text");
        assert_eq!(view.detail, "12/03/2024 · 2,4 MB");
        let json = to_json(&view, "{}");
        assert!(json.contains("\"kind\":\"document\""));
        assert!(json.contains("\"is_folder\":false"));
    }

    #[test]
    fn location_view_with_espaco_e_parte_ocupada() {
        let view = build_location_view(&phone());
        assert_eq!(view.space, "12,3 GB livres de 64 GB");
        assert!((view.used - 0.8078).abs() < 0.001);
        let empty = Location { total: 0, free: 0, ..phone() };
        assert_eq!(build_location_view(&empty).used, 0.0);
    }

    #[test]
    fn describe_path_dentro_e_fora_dos_locais() {
        let locations = [phone()];
        assert_eq!(describe_path(&locations, Path::new("/home/ana/Documentos")), "Telefone > Documentos");
        assert_eq!(describe_path(&locations, Path::new("/mnt/outro")), "/mnt/outro");
        assert_eq!(describe_folder_name(&locations, Path::new("/home/ana")), "Telefone");
        assert_eq!(describe_folder_name(&locations, Path::new("/home/ana/Músicas")), "Músicas");
    }

    #[test]
    fn propriedades_de_pasta_contam_o_conteudo() {
        let folder = Entry::new_folder("/home/ana/Fotos", MARCH_12_2024_14H);
        let measure = Measure { bytes: 2_516_582, folders: 1, files: 12 };
        let view = build_properties_view(&folder, measure, "Telefone".into(), UTC);
        assert_eq!(view.kind, "pasta");
        assert_eq!(view.size, "2,4 MB");
        assert_eq!(view.contents, "1 pasta, 12 arquivos");
        assert_eq!(view.modified, "12/03/2024 14:00");
    }

    #[test]
    fn propriedades_de_arquivo_nao_tem_conteudo() {
        let file = Entry::new_file("/home/ana/música.mp3", 1024, MARCH_12_2024_14H);
        let view = build_properties_view(&file, Measure { bytes: 1024, folders: 0, files: 0 }, "Telefone".into(), UTC);
        assert_eq!((view.kind, view.contents.as_str(), view.size.as_str()), ("música", "", "1 KB"));
    }
}
