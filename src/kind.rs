//! Tipo de cada item, pela extensão: decide o ícone do quadrado na lista, o
//! nome do tipo em "propriedades" e a ordem em "classificar por tipo".

use serde::Serialize;

use crate::names::split_extension;

/// A ordem de declaração é a ordem de "classificar por tipo".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Folder,
    Image,
    Music,
    Video,
    Document,
    Other,
}

const IMAGE_EXT: &[&str] = &["jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "heif", "svg", "tif", "tiff"];
const MUSIC_EXT: &[&str] = &["mp3", "m4a", "aac", "ogg", "oga", "opus", "flac", "wav", "wma", "amr", "mid", "midi"];
const VIDEO_EXT: &[&str] = &["mp4", "m4v", "mkv", "webm", "mov", "avi", "3gp", "wmv", "mpg", "mpeg"];
const DOCUMENT_EXT: &[&str] = &[
    "pdf", "txt", "md", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp", "epub", "html",
    "htm",
];

const KINDS_BY_EXTENSION: &[(FileKind, &[&str])] = &[
    (FileKind::Image, IMAGE_EXT),
    (FileKind::Music, MUSIC_EXT),
    (FileKind::Video, VIDEO_EXT),
    (FileKind::Document, DOCUMENT_EXT),
];

/// Tipo de um arquivo (não pasta) pelo nome.
pub fn classify_file(name: &str) -> FileKind {
    let Some(ext) = split_extension(name).1 else {
        return FileKind::Other;
    };
    let ext = ext.to_lowercase();
    KINDS_BY_EXTENSION
        .iter()
        .find(|(_, extensions)| extensions.contains(&ext.as_str()))
        .map(|(kind, _)| *kind)
        .unwrap_or(FileKind::Other)
}

impl FileKind {
    /// Nome do ícone em Mosaic.Controls/icons.
    pub fn icon(self) -> &'static str {
        match self {
            FileKind::Folder => "folder",
            FileKind::Image => "image",
            FileKind::Music => "music_note_2",
            FileKind::Video => "video",
            FileKind::Document => "document_text",
            FileKind::Other => "document",
        }
    }

    /// Como o tipo aparece em "propriedades".
    pub fn label(self) -> &'static str {
        match self {
            FileKind::Folder => "pasta",
            FileKind::Image => "imagem",
            FileKind::Music => "música",
            FileKind::Video => "vídeo",
            FileKind::Document => "documento",
            FileKind::Other => "arquivo",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_file_reconhece_cada_tipo() {
        assert_eq!(classify_file("praia.jpg"), FileKind::Image);
        assert_eq!(classify_file("captura.png"), FileKind::Image);
        assert_eq!(classify_file("faixa 01.mp3"), FileKind::Music);
        assert_eq!(classify_file("gravação.opus"), FileKind::Music);
        assert_eq!(classify_file("férias.mp4"), FileKind::Video);
        assert_eq!(classify_file("filme.mkv"), FileKind::Video);
        assert_eq!(classify_file("relatório.pdf"), FileKind::Document);
        assert_eq!(classify_file("planilha.xlsx"), FileKind::Document);
    }

    #[test]
    fn classify_file_ignora_maiusculas_da_extensao() {
        assert_eq!(classify_file("IMG_0001.JPG"), FileKind::Image);
        assert_eq!(classify_file("Notas.TXT"), FileKind::Document);
    }

    #[test]
    fn classify_file_devolve_outro_quando_nao_conhece() {
        assert_eq!(classify_file("backup.zip"), FileKind::Other);
        assert_eq!(classify_file("LEIAME"), FileKind::Other);
        assert_eq!(classify_file(".bashrc"), FileKind::Other);
        assert_eq!(classify_file("arquivo."), FileKind::Other);
    }

    #[test]
    fn pasta_vem_antes_dos_outros_tipos() {
        let mut kinds = vec![FileKind::Other, FileKind::Document, FileKind::Folder, FileKind::Video, FileKind::Image, FileKind::Music];
        kinds.sort();
        assert_eq!(
            kinds,
            vec![FileKind::Folder, FileKind::Image, FileKind::Music, FileKind::Video, FileKind::Document, FileKind::Other]
        );
    }

    #[test]
    fn icone_e_rotulo_de_cada_tipo() {
        assert_eq!(FileKind::Folder.icon(), "folder");
        assert_eq!(FileKind::Image.icon(), "image");
        assert_eq!(FileKind::Other.icon(), "document");
        assert_eq!(FileKind::Music.label(), "música");
    }

    #[test]
    fn tipo_vira_texto_minusculo_no_json() {
        assert_eq!(serde_json::to_string(&FileKind::Folder).unwrap(), "\"folder\"");
    }
}
