//! La normalización de texto de la web: sin marcas (NFD sin \p{M}), en minúsculas y con los blancos juntados.
pub fn sin_marcas(s: &str) -> String {
    // las letras latinas con marca más comunes (lo que hace String.normalize('NFD').replace(/\p{M}/gu, ''))
    s.chars().map(|c| match c {
        'á'|'à'|'â'|'ä'|'ã'|'å'|'ā'|'ă'|'ą' => 'a', 'é'|'è'|'ê'|'ë'|'ē'|'ė'|'ę'|'ě' => 'e', 'í'|'ì'|'î'|'ï'|'ī'|'į' => 'i', 'ó'|'ò'|'ô'|'ö'|'õ'|'ō'|'ő' => 'o',
        'ú'|'ù'|'û'|'ü'|'ū'|'ů'|'ű'|'ų' => 'u', 'ñ'|'ń'|'ň' => 'n', 'ç'|'ć'|'č' => 'c', 'ý'|'ÿ' => 'y', 'š'|'ś' => 's', 'ž'|'ź'|'ż' => 'z', 'ř' => 'r', 'ď' => 'd', 'ť' => 't', 'ľ'|'ĺ' => 'l', 'ğ' => 'g',
        'Á'|'À'|'Â'|'Ä'|'Ã'|'Å'|'Ā'|'Ă'|'Ą' => 'A', 'É'|'È'|'Ê'|'Ë'|'Ē'|'Ė'|'Ę'|'Ě' => 'E', 'Í'|'Ì'|'Î'|'Ï'|'Ī'|'Į'|'İ' => 'I', 'Ó'|'Ò'|'Ô'|'Ö'|'Õ'|'Ō'|'Ő' => 'O',
        'Ú'|'Ù'|'Û'|'Ü'|'Ū'|'Ů'|'Ű'|'Ų' => 'U', 'Ñ'|'Ń'|'Ň' => 'N', 'Ç'|'Ć'|'Č' => 'C', 'Ý'|'Ÿ' => 'Y', 'Š'|'Ś' => 'S', 'Ž'|'Ź'|'Ż' => 'Z', 'Ř' => 'R', 'Ď' => 'D', 'Ť' => 'T', 'Ľ'|'Ĺ' => 'L', 'Ğ' => 'G',
        _ => c }).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect()
}
/// docNorm: sin marcas, en minúsculas y con los blancos juntados.
pub fn norm(s: &str) -> String { sin_marcas(s).to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ") }
