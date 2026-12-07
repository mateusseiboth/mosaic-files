//! Textos da tela: tamanho ("2,4 MB"), data ("12/03/2024"), espaço livre
//! ("12,3 GB livres de 64 GB") e a linha sutil de cada item da lista.

const UNITS: &[&str] = &["KB", "MB", "GB", "TB"];
const STEP: f64 = 1024.0;
/// A partir daqui o número aparece sem casa decimal ("150 KB").
const WHOLE_FROM: f64 = 100.0;

/// Tamanho em pt-BR, base 1024, uma casa decimal com vírgula ("2,4 MB"),
/// sem ",0" ("64 GB").
pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format_bytes(bytes);
    }
    let mut value = bytes as f64 / STEP;
    let mut unit = 0;
    // A troca de unidade olha o valor já arredondado: 1023,96 KB vira "1 MB".
    while round_for_display(value) >= STEP && unit < UNITS.len() - 1 {
        value /= STEP;
        unit += 1;
    }
    format!("{} {}", format_decimal(value), UNITS[unit])
}

fn format_bytes(bytes: u64) -> String {
    match bytes {
        1 => "1 byte".to_string(),
        n => format!("{n} bytes"),
    }
}

fn round_for_display(value: f64) -> f64 {
    match value >= WHOLE_FROM {
        true => value.round(),
        false => (value * 10.0).round() / 10.0,
    }
}

fn format_decimal(value: f64) -> String {
    let rounded = round_for_display(value);
    match rounded.fract() == 0.0 {
        true => format!("{}", rounded as u64),
        false => format!("{rounded:.1}").replace('.', ","),
    }
}

pub fn format_space(free: u64, total: u64) -> String {
    format!("{} livres de {}", format_size(free), format_size(total))
}

/// Data e hora de um instante, já no fuso local.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// `secs` (Unix, UTC) somado ao deslocamento do fuso `offset` (segundos).
pub fn to_civil(secs: i64, offset: i64) -> Civil {
    let local = secs + offset;
    let (year, month, day) = civil_from_days(local.div_euclid(86_400));
    let rem = local.rem_euclid(86_400);
    Civil { year, month, day, hour: (rem / 3600) as u32, minute: (rem % 3600 / 60) as u32, second: (rem % 60) as u32 }
}

/// Dias desde 1970-01-01 para (ano, mês, dia), algoritmo de Howard Hinnant.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    // Março é o mês 0 da conta; janeiro e fevereiro caem no ano seguinte.
    let month = mp + 3 - 12 * i64::from(mp >= 10);
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

/// "12/03/2024"
pub fn format_date(secs: i64, offset: i64) -> String {
    let c = to_civil(secs, offset);
    format!("{:02}/{:02}/{:04}", c.day, c.month, c.year)
}

/// "12/03/2024 14:05"
pub fn format_date_time(secs: i64, offset: i64) -> String {
    let c = to_civil(secs, offset);
    format!("{} {:02}:{:02}", format_date(secs, offset), c.hour, c.minute)
}

/// "2024-03-12T14:05:00", o formato do `DeletionDate` da lixeira.
pub fn format_iso_local(secs: i64, offset: i64) -> String {
    let c = to_civil(secs, offset);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", c.year, c.month, c.day, c.hour, c.minute, c.second)
}

/// Linha sutil do item: "12/03/2024 · 2,4 MB"; pastas mostram só a data.
pub fn build_detail(is_folder: bool, size: u64, time: i64, offset: i64) -> String {
    let date = format_date(time, offset);
    match is_folder {
        true => date,
        false => format!("{date} · {}", format_size(size)),
    }
}

/// "1 pasta", "3 arquivos".
pub fn format_count(n: u64, singular: &str, plural: &str) -> String {
    match n {
        1 => format!("1 {singular}"),
        n => format!("{n} {plural}"),
    }
}

/// Deslocamento do fuso local naquele instante (horário de verão incluído).
pub fn local_offset(secs: i64) -> i64 {
    let t = secs as libc::time_t;
    // SAFETY: `tm` é uma struct C simples (zero é válido) e `localtime_r` só
    // escreve nela; os dois ponteiros valem durante a chamada.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let result = unsafe { libc::localtime_r(&t, &mut tm) };
    match result.is_null() {
        true => 0,
        false => tm.tm_gmtoff as i64,
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 12/03/2024 14:00:00 UTC.
    const MARCH_12_2024_14H: i64 = 1_710_252_000;

    #[test]
    fn format_size_em_bytes() {
        assert_eq!(format_size(0), "0 bytes");
        assert_eq!(format_size(1), "1 byte");
        assert_eq!(format_size(512), "512 bytes");
        assert_eq!(format_size(1023), "1023 bytes");
    }

    #[test]
    fn format_size_with_virgula_e_without_zero_decimal() {
        assert_eq!(format_size(1024), "1 KB");
        assert_eq!(format_size(1536), "1,5 KB");
        assert_eq!(format_size(2_516_582), "2,4 MB");
        assert_eq!(format_size(13_207_024_435), "12,3 GB");
        assert_eq!(format_size(68_719_476_736), "64 GB");
    }

    #[test]
    fn format_size_without_decimal_a_partir_de_cem() {
        assert_eq!(format_size(150 * 1024), "150 KB");
        assert_eq!(format_size(512 * 1024 * 1024 + 300 * 1024), "512 MB");
    }

    #[test]
    fn format_size_sobe_de_unidade_depois_de_arredondar() {
        assert_eq!(format_size(1_048_575), "1 MB");
        assert_eq!(format_size(1_099_511_627_776), "1 TB");
    }

    #[test]
    fn format_space_como_no_telefone() {
        assert_eq!(format_space(13_207_024_435, 68_719_476_736), "12,3 GB livres de 64 GB");
    }

    #[test]
    fn format_date_em_pt_br() {
        assert_eq!(format_date(0, 0), "01/01/1970");
        assert_eq!(format_date(MARCH_12_2024_14H, 0), "12/03/2024");
        // 29/02/2000: ano bissexto secular.
        assert_eq!(format_date(951_782_400, 0), "29/02/2000");
        assert_eq!(format_date(1_735_603_200, 0), "31/12/2024");
    }

    #[test]
    fn format_date_usa_o_fuso_local() {
        // Meia-noite UTC de 12/03 ainda é 11/03 às 21h em Brasília (UTC-3).
        let midnight = 1_710_201_600;
        assert_eq!(format_date(midnight, -3 * 3600), "11/03/2024");
        assert_eq!(format_date_time(midnight, -3 * 3600), "11/03/2024 21:00");
    }

    #[test]
    fn format_date_time_with_hora_e_minuto() {
        assert_eq!(format_date_time(MARCH_12_2024_14H + 5 * 60, 0), "12/03/2024 14:05");
    }

    #[test]
    fn format_iso_local_para_a_lixeira() {
        assert_eq!(format_iso_local(MARCH_12_2024_14H + 7, 0), "2024-03-12T14:00:07");
    }

    #[test]
    fn build_detail_de_arquivo_e_de_pasta() {
        assert_eq!(build_detail(false, 2_516_582, MARCH_12_2024_14H, 0), "12/03/2024 · 2,4 MB");
        assert_eq!(build_detail(true, 0, MARCH_12_2024_14H, 0), "12/03/2024");
    }

    #[test]
    fn format_count_no_singular_e_no_plural() {
        assert_eq!(format_count(0, "pasta", "pastas"), "0 pastas");
        assert_eq!(format_count(1, "pasta", "pastas"), "1 pasta");
        assert_eq!(format_count(12, "arquivo", "arquivos"), "12 arquivos");
    }

    #[test]
    fn local_offset_fica_dentro_dos_fusos_reais() {
        assert!(local_offset(MARCH_12_2024_14H).abs() <= 14 * 3600);
    }
}
