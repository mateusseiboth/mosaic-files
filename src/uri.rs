//! Caminhos em forma de URI: o `Path=` do `.trashinfo` (codificado) e o
//! argumento com que o sistema abre o app numa pasta (`%U` do `.desktop`).

use std::path::PathBuf;

const FILE_SCHEME: &str = "file://";

fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte)
}

/// Codifica tudo menos letras, números, `-._~` e `/` ("Relatório 1" vira
/// "Relat%C3%B3rio%201").
pub fn encode_path(path: &str) -> String {
    path.bytes()
        .map(|b| match is_unreserved(b) {
            true => (b as char).to_string(),
            false => format!("%{b:02X}"),
        })
        .collect()
}

pub fn decode_percent(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match decode_escape(bytes, i) {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// O byte de um "%XX" que começa em `i`, se for um escape válido.
fn decode_escape(bytes: &[u8], i: usize) -> Option<u8> {
    if bytes.get(i) != Some(&b'%') {
        return None;
    }
    let pair = bytes.get(i + 1..i + 3)?;
    // from_str_radix aceitaria "+1"; um escape tem exatamente dois dígitos hex.
    if !pair.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()
}

/// "file:///home/ana/Meus%20Docs" ou "/home/ana/Meus Docs" -> o caminho.
/// Qualquer outra coisa (opção, URI de outro esquema) é ignorada.
pub fn parse_start_arg(arg: &str) -> Option<PathBuf> {
    if let Some(rest) = arg.strip_prefix(FILE_SCHEME) {
        return Some(PathBuf::from(decode_percent(rest)));
    }
    arg.starts_with('/').then(|| PathBuf::from(arg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_path_mantem_barras_e_codifica_o_resto() {
        assert_eq!(encode_path("/home/ana/Relatório 1.txt"), "/home/ana/Relat%C3%B3rio%201.txt");
        assert_eq!(encode_path("/a-b_c.d~e"), "/a-b_c.d~e");
    }

    #[test]
    fn decode_percent_desfaz_o_encode() {
        assert_eq!(decode_percent("/home/ana/Relat%C3%B3rio%201.txt"), "/home/ana/Relatório 1.txt");
    }

    #[test]
    fn decode_percent_deixa_escape_invalido_como_esta() {
        assert_eq!(decode_percent("100%"), "100%");
        assert_eq!(decode_percent("%zz"), "%zz");
    }

    #[test]
    fn parse_start_arg_aceita_uri_e_caminho() {
        assert_eq!(parse_start_arg("file:///home/ana/Meus%20Docs"), Some(PathBuf::from("/home/ana/Meus Docs")));
        assert_eq!(parse_start_arg("/home/ana/Downloads"), Some(PathBuf::from("/home/ana/Downloads")));
    }

    #[test]
    fn parse_start_arg_ignora_opcoes() {
        assert_eq!(parse_start_arg("--screenshots=/tmp/x"), None);
        assert_eq!(parse_start_arg("smb://servidor/pasta"), None);
    }
}
