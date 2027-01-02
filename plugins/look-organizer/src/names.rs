pub fn plain(words: &str) -> String {
    let without_accent = |letter: char| match letter {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        letter => letter,
    };
    words.to_lowercase().chars().map(without_accent).collect()
}

pub fn has(name: &str, wanted: &str) -> bool {
    !name.is_empty() && wanted.split_whitespace().all(|word| name.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_found_however_it_is_written() {
        let name = plain("Gorro de Papá Noel Rasta");
        let is_found = |wanted: &str| has(&name, &plain(wanted));
        assert!(is_found("papa") && is_found("PAPÁ") && is_found("rasta gorro") && is_found("noe"));
        assert!(!is_found("corona") && !is_found("gorro corona") && !has("", &plain("gorro")));
    }
}
