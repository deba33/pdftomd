//! Language detection for page text, with `whatlang`.

use std::collections::HashMap;

use whatlang::Lang;

/// Text shorter than this is not used for detection.
const MIN_CHARS: usize = 40;

/// A detected language: a short code (ISO 639-1 for the ten main
/// languages, else whatlang's ISO 639-3 code) and an English name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DetectedLanguage {
    pub code: &'static str,
    pub name: &'static str,
}

fn describe(lang: Lang) -> DetectedLanguage {
    let (code, name) = match lang {
        Lang::Eng => ("en", "English"),
        Lang::Cmn => ("zh", "Mandarin Chinese"),
        Lang::Hin => ("hi", "Hindi"),
        Lang::Spa => ("es", "Spanish"),
        Lang::Ara => ("ar", "Arabic"),
        Lang::Fra => ("fr", "French"),
        Lang::Ben => ("bn", "Bengali"),
        Lang::Por => ("pt", "Portuguese"),
        Lang::Rus => ("ru", "Russian"),
        Lang::Urd => ("ur", "Urdu"),
        // Names as the app lists them.
        Lang::Ori => ("or", "Odia"),
        Lang::Sin => ("si", "Sinhala"),
        other => (other.code(), other.eng_name()),
    };
    DetectedLanguage { code, name }
}

/// The language of `text`, when there is enough of it to tell.
pub fn detect(text: &str) -> Option<DetectedLanguage> {
    if text.chars().filter(|c| c.is_alphabetic()).count() < MIN_CHARS {
        return None;
    }
    let info = whatlang::detect(text)?;
    // Single pages are noisy; the document language is a majority over pages.
    (info.is_reliable() || info.confidence() >= 0.3).then(|| describe(info.lang()))
}

/// Counts page languages and reports the most common one.
#[derive(Debug, Default)]
pub struct LanguageTally {
    counts: HashMap<DetectedLanguage, usize>,
    reported: Option<DetectedLanguage>,
}

impl LanguageTally {
    /// Adds a page; returns the document language when it changes.
    pub fn add(&mut self, language: DetectedLanguage) -> Option<DetectedLanguage> {
        *self.counts.entry(language).or_default() += 1;
        let top = self.top()?;
        if self.reported.as_ref() != Some(&top) {
            self.reported = Some(top.clone());
            return Some(top);
        }
        None
    }

    /// The most common language so far.
    pub fn top(&self) -> Option<DetectedLanguage> {
        self.counts.iter().max_by_key(|(l, n)| (**n, std::cmp::Reverse(l.code))).map(|(l, _)| l.clone())
    }

    /// `(pages in the top language, pages with a detected language)`.
    pub fn share(&self) -> (usize, usize) {
        let total = self.counts.values().sum();
        let top = self.top().and_then(|l| self.counts.get(&l).copied()).unwrap_or(0);
        (top, total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_languages() {
        let en = "The quick brown fox jumps over the lazy dog while the farmer watches from the field.";
        assert_eq!(detect(en).map(|l| l.code), Some("en"));
        let hi = "भारत एक विशाल देश है जिसमें अनेक भाषाएँ बोली जाती हैं और यहाँ की संस्कृति बहुत पुरानी है।";
        assert_eq!(detect(hi).map(|l| l.code), Some("hi"));
        let ru = "Москва является столицей России и одним из крупнейших городов мира по численности населения.";
        assert_eq!(detect(ru).map(|l| l.code), Some("ru"));
        assert_eq!(detect("too short"), None);
    }

    #[test]
    fn tally_reports_changes_of_the_majority() {
        let en = DetectedLanguage { code: "en", name: "English" };
        let fr = DetectedLanguage { code: "fr", name: "French" };
        let mut tally = LanguageTally::default();
        assert_eq!(tally.add(fr.clone()), Some(fr.clone()));
        assert_eq!(tally.add(en.clone()), Some(en.clone()), "a tie goes to the earlier code alphabetically");
        assert_eq!(tally.add(en.clone()), None);
        assert_eq!(tally.share(), (2, 3));
    }
}
