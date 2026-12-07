//! "classificar": pastas sempre primeiro, depois por nome, data, tamanho ou
//! tipo. Nomes comparam sem maiúsculas e sem acento ("água" fica entre
//! "abacate" e "banana"), como uma pessoa espera.

use std::cmp::Ordering;

use crate::storage::Entry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Date,
    Size,
    Kind,
}

impl SortKey {
    /// A chave como a tela guarda ("nome", "data", "tamanho", "tipo").
    pub fn parse(key: &str) -> SortKey {
        match key {
            "data" => SortKey::Date,
            "tamanho" => SortKey::Size,
            "tipo" => SortKey::Kind,
            _ => SortKey::Name,
        }
    }
}

/// Texto para comparar e buscar: minúsculo e sem acento.
pub fn fold_text(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).map(fold_char).collect()
}

fn fold_char(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

pub fn sort_entries(entries: &mut [Entry], key: SortKey) {
    entries.sort_by(|a, b| compare_folders_first(a, b).then_with(|| compare_by(key, a, b)).then_with(|| compare_names(a, b)));
}

fn compare_folders_first(a: &Entry, b: &Entry) -> Ordering {
    b.is_folder.cmp(&a.is_folder)
}

fn compare_by(key: SortKey, a: &Entry, b: &Entry) -> Ordering {
    match key {
        SortKey::Name => compare_names(a, b),
        // Mais recentes e maiores primeiro, como no telefone.
        SortKey::Date => b.time.cmp(&a.time),
        SortKey::Size => b.size.cmp(&a.size),
        SortKey::Kind => a.kind.cmp(&b.kind),
    }
}

fn compare_names(a: &Entry, b: &Entry) -> Ordering {
    fold_text(&a.name).cmp(&fold_text(&b.name)).then_with(|| a.name.cmp(&b.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64, time: i64) -> Entry {
        Entry::new_file(format!("/x/{name}"), size, time)
    }

    fn folder(name: &str, time: i64) -> Entry {
        Entry::new_folder(format!("/x/{name}"), time)
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    fn sample() -> Vec<Entry> {
        vec![
            file("Banana.txt", 300, 30),
            folder("Zebra", 10),
            file("água.mp3", 100, 50),
            file("abacate.jpg", 200, 40),
            folder("Ônibus", 20),
        ]
    }

    #[test]
    fn fold_text_tira_acento_e_maiuscula() {
        assert_eq!(fold_text("Ônibus Água Ção"), "onibus agua cao");
    }

    #[test]
    fn sort_by_nome_pastas_primeiro_e_acento_nao_atrapalha() {
        let mut entries = sample();
        sort_entries(&mut entries, SortKey::Name);
        assert_eq!(names(&entries), ["Ônibus", "Zebra", "abacate.jpg", "água.mp3", "Banana.txt"]);
    }

    #[test]
    fn sort_by_data_mais_recentes_primeiro_with_pastas_antes() {
        let mut entries = sample();
        sort_entries(&mut entries, SortKey::Date);
        assert_eq!(names(&entries), ["Ônibus", "Zebra", "água.mp3", "abacate.jpg", "Banana.txt"]);
    }

    #[test]
    fn sort_by_tamanho_maiores_primeiro_with_pastas_by_nome() {
        let mut entries = sample();
        sort_entries(&mut entries, SortKey::Size);
        assert_eq!(names(&entries), ["Ônibus", "Zebra", "Banana.txt", "abacate.jpg", "água.mp3"]);
    }

    #[test]
    fn sort_by_tipo_imagem_musica_documento() {
        let mut entries = sample();
        sort_entries(&mut entries, SortKey::Kind);
        assert_eq!(names(&entries), ["Ônibus", "Zebra", "abacate.jpg", "água.mp3", "Banana.txt"]);
    }

    #[test]
    fn empate_de_nome_dobrado_desempata_pelo_original() {
        let mut entries = vec![file("foto.jpg", 1, 1), file("Foto.jpg", 1, 1)];
        sort_entries(&mut entries, SortKey::Name);
        assert_eq!(names(&entries), ["Foto.jpg", "foto.jpg"]);
    }

    #[test]
    fn parse_da_chave_da_tela() {
        assert_eq!(SortKey::parse("nome"), SortKey::Name);
        assert_eq!(SortKey::parse("data"), SortKey::Date);
        assert_eq!(SortKey::parse("tamanho"), SortKey::Size);
        assert_eq!(SortKey::parse("tipo"), SortKey::Kind);
        assert_eq!(SortKey::parse("qualquer"), SortKey::Name);
    }
}
