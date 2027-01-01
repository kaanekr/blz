#![allow(dead_code)]
//! Önceki motorun kaydedilmiş çıktıları (tests/golden) ile karşılaştırma yardımcıları.
use flate2::read::GzDecoder;
use serde::Serialize;
use serde_json::Value;
use std::io::Read;

pub fn golden(name: &str) -> Value {
    let path = format!("{}/tests/golden/{name}.json.gz", env!("CARGO_MANIFEST_DIR"));
    let mut text = String::new();
    GzDecoder::new(std::fs::File::open(path).unwrap())
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

/// JSON farklarını toplar. null, eksik alan ve `false` varsayılanı ayrı sayılmaz; sayılar 1e-6 toleranslıdır.
pub fn diff(path: &str, want: &Value, got: &Value, out: &mut Vec<String>) {
    match (want, got) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            if (a - b).abs() > 1e-6 * a.abs().max(1.0) {
                out.push(format!("{path}: beklenen {a}, çıkan {b}"));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(format!(
                    "{path}: uzunluk beklenen {}, çıkan {}\n   {want}\n   {got}",
                    a.len(),
                    b.len()
                ));
                return;
            }
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                diff(&format!("{path}[{i}]"), x, y, out);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
                let (x, y) = (a.get(key).unwrap_or(&Value::Null), b.get(key).unwrap_or(&Value::Null));
                if (x.is_null() && y == &Value::Bool(false)) || (y.is_null() && x == &Value::Bool(false)) {
                    continue;
                }
                diff(&format!("{path}.{key}"), x, y, out);
            }
        }
        _ if want == got => {}
        _ => out.push(format!("{path}: beklenen {want}, çıkan {got}")),
    }
}

/// Biriken farkların ilk birkaçını göstererek testi düşürür.
pub fn finish(out: Vec<String>) {
    let shown: Vec<_> = out.iter().take(12).cloned().collect();
    assert!(out.is_empty(), "{} fark; ilkleri:\n{}", out.len(), shown.join("\n"));
}

pub fn compare(path: &str, want: &Value, got: &impl Serialize, out: &mut Vec<String>) {
    diff(path, want, &serde_json::to_value(got).unwrap(), out);
}
