/// Limpieza ligera post-ASR para dictado en español.
pub fn clean(text: &str) -> String {
    let mut t = text.trim().to_string();

    // Whisper a veces rodea con comillas o espacios raros
    t = t.trim_matches(|c: char| c == '"' || c == '\'' || c == '“' || c == '”').to_string();
    t = t.replace('\r', " ").replace('\n', " ");
    while t.contains("  ") {
        t = t.replace("  ", " ");
    }

    // Muletillas al inicio. «este» solo cuenta con coma: «este informe» es parte del dictado.
    loop {
        let (word, rest) = t.split_once(' ').unwrap_or((&t, ""));
        let filler = matches!(word.to_lowercase().as_str(), "eh" | "eh," | "este," | "mmm" | "mmm," | "mm" | "mm," | "ah" | "ah,");
        if !filler || rest.is_empty() {
            break;
        }
        t = rest.to_string();
    }

    t.trim().to_string()
}

/// Lo que Whisper inventa cuando solo hay silencio. Vale para el texto completo, no para una parte:
/// un dictado que nombra unos subtítulos no se bota.
pub fn is_silence(text: &str) -> bool {
    let t = text.trim().trim_end_matches(['.', '!']).to_lowercase();
    let credits = ["subtitulos realizados", "subtítulos realizados", "subtitles by"];
    matches!(t.as_str(), "" | "you" | "thank you" | "thanks for watching")
        || (credits.iter().any(|c| t.starts_with(c)) && t.split_whitespace().count() <= 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_dictated_stays() {
        assert_eq!(clean("este informe va mañana"), "este informe va mañana");
        assert_eq!(clean("Eh, este, hola"), "hola");
        assert!(!is_silence("Revisa el video: dice subtitles by Ana y falta corregir el minuto tres."));
        assert!(!is_silence("Subtítulos realizados ayer por el equipo; falta que Ana revise los tres últimos y los mande"));
        assert!(is_silence("Subtítulos realizados por la comunidad de Amara.org"));
        assert!(is_silence(" Thank you."));
    }

    #[test]
    fn strips_filler() {
        assert_eq!(clean("  eh hola mundo  "), "hola mundo");
    }
}
