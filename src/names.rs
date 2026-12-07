//! Nomes de arquivos e pastas: separar a extensão, validar o que o usuário
//! digitou e achar um nome livre ("Nova pasta (2)", "foto (2).jpg").

/// Caracteres recusados em qualquer local. Além de `/`, entram os que o
/// FAT/exFAT do cartão SD não aceita, para o nome valer nos dois lugares.
const FORBIDDEN: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
const MAX_NAME_BYTES: usize = 255;
const RESERVED: &[&str] = &[".", ".."];

pub const NEW_FOLDER_NAME: &str = "Nova pasta";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    Forbidden,
    Reserved,
    Hidden,
    TooLong,
    Taken,
}

impl NameError {
    pub fn message(self) -> &'static str {
        match self {
            NameError::Empty => "Digite um nome.",
            NameError::Forbidden => "O nome não pode ter \\ / : * ? \" < > |",
            NameError::Reserved => "Escolha outro nome.",
            NameError::Hidden => "O nome não pode começar com ponto.",
            NameError::TooLong => "O nome é muito longo.",
            NameError::Taken => "Já existe um item com esse nome.",
        }
    }
}

/// "foto.jpg" -> ("foto", Some("jpg")). Sem extensão quando não há ponto,
/// quando o nome começa com o ponto (".bashrc") ou termina nele ("nome.").
pub fn split_extension(name: &str) -> (&str, Option<&str>) {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => (stem, Some(ext)),
        _ => (name, None),
    }
}

type NameRule = fn(&str) -> Option<NameError>;

/// Regras na ordem em que a mensagem deve aparecer: a primeira que recusa vence.
const NAME_RULES: &[NameRule] = &[when_empty, when_forbidden, when_reserved, when_hidden, when_too_long];

fn when_empty(name: &str) -> Option<NameError> {
    name.is_empty().then_some(NameError::Empty)
}

fn when_forbidden(name: &str) -> Option<NameError> {
    name.chars().any(|c| FORBIDDEN.contains(&c) || c.is_control()).then_some(NameError::Forbidden)
}

fn when_reserved(name: &str) -> Option<NameError> {
    RESERVED.iter().any(|r| *r == name).then_some(NameError::Reserved)
}

/// Começar com ponto esconde o item da lista, e ele "sumiria" ao ser criado.
fn when_hidden(name: &str) -> Option<NameError> {
    name.starts_with('.').then_some(NameError::Hidden)
}

fn when_too_long(name: &str) -> Option<NameError> {
    (name.len() > MAX_NAME_BYTES).then_some(NameError::TooLong)
}

/// Confere o nome digitado e devolve ele sem os espaços das pontas.
pub fn validate_name(name: &str) -> Result<String, NameError> {
    let name = name.trim();
    match NAME_RULES.iter().find_map(|rule| rule(name)) {
        Some(error) => Err(error),
        None => Ok(name.to_string()),
    }
}

/// O próprio `name` se estiver livre; senão "nome (2)", "nome (3)"... Em
/// arquivos o número entra antes da extensão; em pastas, no fim.
pub fn build_unique_name(name: &str, is_folder: bool, is_taken: impl Fn(&str) -> bool) -> String {
    if !is_taken(name) {
        return name.to_string();
    }
    let (stem, ext) = match is_folder {
        true => (name, None),
        false => split_extension(name),
    };
    (2u32..)
        .map(|n| build_numbered_name(stem, ext, n))
        .find(|candidate| !is_taken(candidate))
        .unwrap_or_else(|| name.to_string())
}

fn build_numbered_name(stem: &str, ext: Option<&str>, n: u32) -> String {
    match ext {
        Some(ext) => format!("{stem} ({n}).{ext}"),
        None => format!("{stem} ({n})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken_in<'a>(names: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
        move |candidate: &str| names.iter().any(|n| *n == candidate)
    }

    #[test]
    fn split_extension_separa_a_ultima_extensao() {
        assert_eq!(split_extension("foto.jpg"), ("foto", Some("jpg")));
        assert_eq!(split_extension("backup.tar.gz"), ("backup.tar", Some("gz")));
        assert_eq!(split_extension("LEIAME"), ("LEIAME", None));
        assert_eq!(split_extension(".bashrc"), (".bashrc", None));
        assert_eq!(split_extension("nome."), ("nome.", None));
    }

    #[test]
    fn validate_name_aceita_nome_comum_e_tira_espacos() {
        assert_eq!(validate_name("Férias 2024"), Ok("Férias 2024".to_string()));
        assert_eq!(validate_name("  Relatório.pdf  "), Ok("Relatório.pdf".to_string()));
    }

    #[test]
    fn validate_name_recusa_nome_vazio() {
        assert_eq!(validate_name(""), Err(NameError::Empty));
        assert_eq!(validate_name("   "), Err(NameError::Empty));
    }

    #[test]
    fn validate_name_recusa_caracteres_proibidos() {
        for name in ["a/b", "a\\b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "a\nb"] {
            assert_eq!(validate_name(name), Err(NameError::Forbidden), "{name:?}");
        }
    }

    #[test]
    fn validate_name_recusa_ponto_e_ponto_ponto() {
        assert_eq!(validate_name("."), Err(NameError::Reserved));
        assert_eq!(validate_name(".."), Err(NameError::Reserved));
    }

    #[test]
    fn validate_name_recusa_nome_oculto() {
        assert_eq!(validate_name(".oculto"), Err(NameError::Hidden));
    }

    #[test]
    fn validate_name_recusa_nome_longo_demais() {
        assert_eq!(validate_name(&"a".repeat(255)).map(|n| n.len()), Ok(255));
        assert_eq!(validate_name(&"a".repeat(256)), Err(NameError::TooLong));
        // 128 "ç" = 256 bytes: o limite do sistema de arquivos é em bytes.
        assert_eq!(validate_name(&"ç".repeat(128)), Err(NameError::TooLong));
    }

    #[test]
    fn mensagens_de_nome_without_travessao() {
        let errors = [NameError::Empty, NameError::Forbidden, NameError::Reserved, NameError::Hidden, NameError::TooLong, NameError::Taken];
        assert!(errors.iter().all(|e| !e.message().contains('—')));
    }

    #[test]
    fn build_unique_name_mantem_o_nome_livre() {
        assert_eq!(build_unique_name(NEW_FOLDER_NAME, true, taken_in(&[])), "Nova pasta");
    }

    #[test]
    fn build_unique_name_numera_a_partir_de_dois() {
        assert_eq!(build_unique_name("Nova pasta", true, taken_in(&["Nova pasta"])), "Nova pasta (2)");
        assert_eq!(
            build_unique_name("Nova pasta", true, taken_in(&["Nova pasta", "Nova pasta (2)"])),
            "Nova pasta (3)"
        );
    }

    #[test]
    fn build_unique_name_numera_antes_da_extensao_em_arquivos() {
        assert_eq!(build_unique_name("foto.jpg", false, taken_in(&["foto.jpg"])), "foto (2).jpg");
    }

    #[test]
    fn build_unique_name_nao_separa_extensao_de_pasta() {
        assert_eq!(build_unique_name("fotos.2024", true, taken_in(&["fotos.2024"])), "fotos.2024 (2)");
    }
}
