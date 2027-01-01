//! Sayı ve metin davranışını önceki motorla birebir tutan küçük yardımcılar.

/// `Math.round`: yarımlar artı sonsuza yuvarlanır (Rust'ın `round`'u sıfırdan uzağa yuvarlar).
pub fn round(v: f64) -> f64 {
    let f = v.floor();
    if v - f >= 0.5 {
        f + 1.0
    } else {
        f
    }
}

pub fn round1(v: f64) -> f64 {
    round(v * 10.0) / 10.0
}

pub fn round2(v: f64) -> f64 {
    round(v * 100.0) / 100.0
}

/// `Math.max(lo, Math.min(hi, v))`; NaN yayılır.
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_nan() {
        v
    } else {
        v.min(hi).max(lo)
    }
}

pub fn unit(v: f64) -> f64 {
    clamp(v, 0.0, 1.0)
}

/// Sayıyı şablon dizgisindeki gibi yazar: 3 -> "3", 0.5 -> "0.5", -0 -> "0".
pub fn num(v: f64) -> String {
    if v == 0.0 {
        "0".into()
    } else {
        format!("{v}")
    }
}

/// `toFixed`: ikilik değerin tam ondalığına göre, yarımlar sıfırdan uzağa.
pub fn to_fixed(v: f64, digits: usize) -> String {
    let scale = 10f64.powi(digits as i32);
    let scaled = v.abs() * scale;
    // Çarpım tam yarıma denk gelirse gerçek değerin yarımın altında kalıp kalmadığına bak.
    let text = if scaled.fract() == 0.5 && v.abs() == scaled / scale && exact_half(v.abs(), digits) {
        format!("{:.*}", digits, (scaled.floor() + 1.0) / scale)
    } else {
        format!("{:.*}", digits, v.abs())
    };
    if v < 0.0 {
        format!("-{text}")
    } else {
        text
    }
}

fn exact_half(v: f64, digits: usize) -> bool {
    let long = format!("{v:.60}");
    let frac = long.split('.').nth(1).unwrap_or("");
    frac.as_bytes().get(digits) == Some(&b'5') && frac[digits + 1..].bytes().all(|b| b == b'0')
}

/// `toLocaleString("tr-TR")` (tam sayılar): 12345 -> "12.345".
pub fn group_tr(v: i64) -> String {
    let digits = v.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if v < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// `toLocaleLowerCase("tr")`: I -> ı, İ -> i.
pub fn lower_tr(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'I' => vec!['ı'],
            'İ' => vec!['i'],
            _ => c.to_lowercase().collect(),
        })
        .collect()
}

/// Puanı yüksekten alçağa sıralamak için; sıralama kararlıdır, NaN eşit sayılır.
pub fn desc(a: f64, b: f64) -> std::cmp::Ordering {
    b.partial_cmp(&a).unwrap_or(std::cmp::Ordering::Equal)
}

/// `[...new Set(list)]`: ilk görülme sırasını korur.
pub fn unique<T: PartialEq>(list: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for v in list {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_like_the_previous_engine() {
        assert_eq!(
            (round(2.5), round(-2.5), round(-0.4), round(0.49999999999999994)),
            (3.0, -2.0, 0.0, 0.0)
        );
        assert_eq!(
            (to_fixed(2.5, 0), to_fixed(1.25, 1), to_fixed(1.005, 2), to_fixed(-1.5, 0)),
            ("3".into(), "1.3".into(), "1.00".into(), "-2".into())
        );
        assert_eq!(
            (num(3.0), num(0.1 + 0.2), num(-0.0)),
            ("3".into(), "0.30000000000000004".into(), "0".into())
        );
        assert_eq!((group_tr(1234567), group_tr(999)), ("1.234.567".into(), "999".into()));
        assert_eq!(lower_tr("IŞIĞI İ"), "ışığı i");
    }
}
