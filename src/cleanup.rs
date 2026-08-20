/// Limpieza ligera post-ASR para dictado en español.
pub fn clean(text: &str) -> String {
    let mut t = text.trim().to_string();

    // Whisper a veces rodea con comillas o espacios raros
    t = t.trim_matches(|c: char| c == '"' || c == '\'' || c == '“' || c == '”').to_string();
    t = t.replace('\r', " ").replace('\n', " ");
    while t.contains("  ") {
        t = t.replace("  ", " ");
    }

    // Fillers comunes (solo al inicio / como tokens sueltos simples)
    for filler in [
        "eh ", "eh, ", "este ", "este, ", "mmm ", "mm ", "ah ", "ah, ", "o sea, o sea",
    ] {
        if let Some(rest) = t.strip_prefix(filler) {
            t = rest.to_string();
        }
        if let Some(rest) = t.strip_prefix(&filler.to_ascii_uppercase()) {
            t = rest.to_string();
        }
    }

    // Hallucination típica de silence
    let lower = t.to_lowercase();
    if lower == "you" || lower == "thanks for watching" || lower == "thank you" || lower == "." {
        return String::new();
    }
    if lower.contains("subtitulos realizados") || lower.contains("subtitles by") {
        return String::new();
    }

    t.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_filler() {
        assert_eq!(clean("  eh hola mundo  "), "hola mundo");
    }
}
