//! Temps de lecture d'un texte à voix haute : un calcul simple, sans intelligence artificielle.

use crate::model::*;

/// Débits proposés, en mots par minute : lent, normal, rapide.
pub const RATES: [u32; 3] = [130, VOICE_RATE, 180];

/// Pause après une virgule ou un point-virgule, et après une phrase, en secondes.
const SHORT: f64 = 0.25;
const LONG: f64 = 0.5;

/// Mots à dire et secondes de pause. Les indications entre crochets ne se disent pas ; un nombre en chiffres
/// compte un mot par chiffre.
pub fn measure(text: &str) -> (usize, f64) {
    let mut words = 0;
    let mut pause = 0.0;
    let mut depth = 0usize;
    // Mot en cours ; dernier signe de ponctuation compté.
    let (mut letters, mut gap) = (false, 0.0_f64);
    let chars: Vec<char> = text.chars().collect();
    for (i, c) in chars.iter().copied().enumerate() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => {
                depth -= 1;
                continue;
            }
            _ => {}
        }
        if depth > 0 {
            continue;
        }
        let digit = |k: Option<usize>| k.and_then(|k| chars.get(k)).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() {
            words += 1;
        } else if c.is_alphabetic() {
            if !letters {
                words += 1;
            }
            letters = true;
        } else if !matches!(c, '\'' | '’' | '-' | '‑') {
            letters = false;
        }
        // « 3,5 » et « 10:30 » ne marquent pas de pause.
        let inside = digit(i.checked_sub(1)) && digit(Some(i + 1));
        let p = match c {
            '.' | '?' | '!' | '…' if !inside => LONG,
            ',' | ';' | ':' if !inside => SHORT,
            c if c.is_whitespace() => continue,
            _ => {
                gap = 0.0;
                continue;
            }
        };
        // « … » et « ?! » ne font qu'une pause ; un texte ne commence pas par une pause.
        if words > 0 && p > gap {
            pause += p - gap;
            gap = p;
        }
    }
    (words, pause)
}

/// Temps de lecture, en secondes.
pub fn seconds(text: &str, rate: u32) -> f64 {
    let (words, pause) = measure(text);
    if words == 0 { 0.0 } else { words as f64 * 60.0 / rate.max(1) as f64 + pause }
}

/// Texte lu d'un plan : ses champs lus à voix haute, l'un après l'autre.
pub fn shot_seconds(p: &Project, i: usize) -> f64 {
    p.setup.fields.iter().filter(|f| f.is_spoken()).map(|f| seconds(p.shots[i].value(&f.id), p.voice_rate)).sum()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    /// Rang du plan.
    pub shot: usize,
    pub seconds: f64,
    /// Temps libre jusqu'au prochain texte lu ou à la fin de la séquence ; `None` : une durée manque.
    pub room: Option<f64>,
}

impl Voice {
    /// Secondes en trop.
    pub fn over(&self) -> Option<f64> {
        self.room.map(|r| self.seconds - r).filter(|d| *d > 0.05)
    }
}

/// Voix de chaque plan qui en a une.
pub fn voices(p: &Project) -> Vec<Voice> {
    let time: Vec<f64> = (0..p.shots.len()).map(|i| shot_seconds(p, i)).collect();
    let mut out = Vec::new();
    for i in (0..p.shots.len()).filter(|i| time[*i] > 0.0) {
        let mut room = 0.0;
        let mut known = true;
        for k in i..p.shots.len() {
            if k > i && (time[k] > 0.0 || p.shots[k].seq != p.shots[i].seq) {
                break;
            }
            match parse_duration(&p.shots[k].duree).filter(|d| *d > 0.0) {
                Some(d) => room += d,
                None => {
                    known = false;
                    break;
                }
            }
        }
        // Ce que l'on connaît peut déjà suffire.
        let room = if known || room >= time[i] { Some(room) } else { None };
        out.push(Voice { shot: i, seconds: time[i], room });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;

    #[test]
    fn mots_et_pauses() {
        assert_eq!(measure(""), (0, 0.0));
        assert_eq!(measure("Bonjour tout le monde."), (4, 0.5));
        assert_eq!(measure("L'été, peut-être… demain ?!"), (3, 0.25 + 0.5 + 0.5));
        assert_eq!(measure("En 2026, 3,5 fois [vite, en riant !] plus."), (1 + 4 + 2 + 1 + 1, 0.25 + 0.5));
        assert_eq!(measure("... — [seul]"), (0, 0.0));
        assert_eq!(measure("À 10:30"), (5, 0.0));
        assert_eq!(measure("oui]. [non"), (1, 0.5));
        // 20 mots à 150 mots par minute, et un point.
        assert!((seconds(&format!("{}.", ["mot"; 20].join(" ")), 150) - 8.5).abs() < 1e-9);
    }

    #[test]
    fn voix_sur_plusieurs_plans() {
        let mut p = Project::create(Setup::default(), Lang::FR, 5);
        // 10 mots à 150 par minute : 4 s, plus 0,5.
        let text = format!("{}.", ["mot"; 10].join(" "));
        p.shots[0].set_value("voix", text.clone());
        assert_eq!(voices(&p)[0].over(), None, "sans durée, pas d'alerte");
        p.shots[0].duree = "3".into();
        assert_eq!(voices(&p)[0].over(), None, "le plan suivant n'a pas de durée");
        p.shots[1].duree = "1".into();
        p.shots[2].set_value("voix", "oui".into());
        p.shots[2].duree = "2".into();
        let v = voices(&p);
        assert_eq!(v.len(), 2);
        assert!((v[0].over().unwrap() - 0.5).abs() < 1e-9, "elle déborde sur le plan 3, qui parle");
        p.shots[1].duree = "1,6".into();
        assert_eq!(voices(&p)[0].over(), None);
        // Une fin de séquence l'arrête aussi.
        let id = p.shots[0].id;
        p.make_sequence(&[id], "A");
        assert!((voices(&p)[0].over().unwrap() - 1.5).abs() < 1e-9);
        // Le texte à l'écran ne se lit pas, sauf si on le demande.
        p.shots[0].set_value("texte", text);
        assert_eq!(voices(&p)[0].seconds, 4.5);
        p.setup.fields.iter_mut().find(|f| f.id == "texte").unwrap().spoken = Some(true);
        assert_eq!(voices(&p)[0].seconds, 9.0);
        p.setup.fields.iter_mut().for_each(|f| f.spoken = Some(false));
        assert!(voices(&p).is_empty());
    }
}
