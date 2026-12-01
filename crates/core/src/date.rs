//! Dates du calendrier, à l'heure locale.

use crate::i18n::Lang;

/// Décalage avec le temps universel, en secondes, à l'instant `secs`.
#[cfg(unix)]
fn offset(secs: i64) -> i64 {
    // SAFETY: `localtime_r` ne fait qu'écrire dans `tm`, qui nous appartient.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let t = secs as libc::time_t;
        if libc::localtime_r(&t, &mut tm).is_null() { 0 } else { tm.tm_gmtoff as i64 }
    }
}
#[cfg(not(unix))]
fn offset(_: i64) -> i64 {
    0
}

/// (année, mois, jour) d'un nombre de jours depuis 1970.
fn civil(days: i64) -> (i64, usize, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m as usize, doy - (153 * mp + 2) / 5 + 1)
}

const MONTHS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai##mois", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

/// « 1 décembre 2026 », pour un instant en millisecondes.
pub fn long(ms: u64, lang: Lang) -> String {
    let secs = (ms / 1000) as i64;
    let (y, m, d) = civil((secs + offset(secs)).div_euclid(86_400));
    let first = if d == 1 && lang == Lang::FR { "1er".to_string() } else { d.to_string() };
    lang.fill("{jour} {mois} {an}", &[("jour", &first), ("mois", &lang.tr(MONTHS[m - 1])), ("an", &y)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendrier() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_788), (2026, 12, 1));
        // À midi, la date est la même dans presque tous les fuseaux.
        assert_eq!(long(20_788 * 86_400_000 + 43_200_000, Lang::FR), "1er décembre 2026");
        assert_eq!(long(20_789 * 86_400_000 + 43_200_000, Lang::EN), "December 2, 2026");
    }
}
