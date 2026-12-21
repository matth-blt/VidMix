use std::sync::OnceLock;

static FRENCH: OnceLock<bool> = OnceLock::new();

/// Whether a locale tag such as `fr-CA` or `fr_FR.UTF-8` designates French.
pub fn is_french_locale(locale: &str) -> bool {
    let language = locale
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or_default();
    language.eq_ignore_ascii_case("fr")
}

/// Whether the user interface language of the system is French; English is used otherwise.
pub fn is_french() -> bool {
    *FRENCH.get_or_init(|| sys_locale::get_locale().is_some_and(|locale| is_french_locale(&locale)))
}

/// Language code handed to the webviews.
pub fn lang() -> &'static str {
    if is_french() {
        "fr"
    } else {
        "en"
    }
}

/// Picks the French or English variant of a message; only the chosen one is evaluated.
macro_rules! text {
    ($fr:expr, $en:expr $(,)?) => {
        if $crate::i18n::is_french() {
            $fr
        } else {
            $en
        }
    };
}

pub(crate) use text;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_french_locales() {
        for locale in ["fr", "fr-FR", "fr_CA.UTF-8", "FR-be", "fr@euro"] {
            assert!(is_french_locale(locale), "{locale}");
        }
        for locale in ["en-US", "C", "POSIX", "de_DE.UTF-8", "fur", ""] {
            assert!(!is_french_locale(locale), "{locale}");
        }
    }
}
