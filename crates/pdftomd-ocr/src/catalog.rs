//! The model packs the app can download, pinned to exact revisions.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pack {
    /// Text detection and recognition: needed to read scanned pages.
    Text,
    /// Layout regions and table structure.
    Layout,
    /// Formula to LaTeX.
    Math,
    /// Recognition model. Latin script: German, Italian, Vietnamese and more.
    Latin,
    /// Recognition model. Cyrillic script: Bulgarian, Serbian, Kazakh and more.
    Cyrillic,
    /// Recognition model. East Slavic: Russian, Ukrainian, Belarusian.
    Eslav,
    /// Recognition model. Devanagari script: Hindi, Marathi, Nepali and more.
    Devanagari,
    /// Recognition model. Arabic script: Arabic, Urdu, Persian and more.
    Arabic,
    /// Recognition model. Korean.
    Korean,
    /// Recognition model. Greek.
    Greek,
    /// Recognition model. Thai.
    Thai,
    /// Recognition model. Tamil.
    Tamil,
    /// Recognition model. Telugu.
    Telugu,
    /// A Tesseract model, for scripts PaddleOCR has no model for. Basic quality.
    Tesseract(TessModel),
}

/// Tesseract `tessdata_best` models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TessModel {
    Amharic,
    Armenian,
    Assamese,
    Bengali,
    BengaliScript,
    Burmese,
    Georgian,
    Gujarati,
    Hebrew,
    Kannada,
    Khmer,
    Lao,
    Malayalam,
    Odia,
    Punjabi,
    Sinhala,
    Tibetan,
}

impl TessModel {
    pub const ALL: [TessModel; 17] = [
        TessModel::Amharic,
        TessModel::Armenian,
        TessModel::Assamese,
        TessModel::Bengali,
        TessModel::BengaliScript,
        TessModel::Burmese,
        TessModel::Georgian,
        TessModel::Gujarati,
        TessModel::Hebrew,
        TessModel::Kannada,
        TessModel::Khmer,
        TessModel::Lao,
        TessModel::Malayalam,
        TessModel::Odia,
        TessModel::Punjabi,
        TessModel::Sinhala,
        TessModel::Tibetan,
    ];

    /// The model file under `tessdata_best/`, without `.traineddata`.
    pub fn file(self) -> &'static str {
        match self {
            TessModel::Amharic => "amh",
            TessModel::Armenian => "hye",
            TessModel::Assamese => "asm",
            TessModel::Bengali => "ben",
            TessModel::BengaliScript => "script/Bengali",
            TessModel::Burmese => "mya",
            TessModel::Georgian => "kat",
            TessModel::Gujarati => "guj",
            TessModel::Hebrew => "heb",
            TessModel::Kannada => "kan",
            TessModel::Khmer => "khm",
            TessModel::Lao => "lao",
            TessModel::Malayalam => "mal",
            TessModel::Odia => "ori",
            TessModel::Punjabi => "pan",
            TessModel::Sinhala => "sin",
            TessModel::Tibetan => "bod",
        }
    }
}

impl Pack {
    pub const ALL: [Pack; 30] = [
        Pack::Text,
        Pack::Layout,
        Pack::Math,
        Pack::Latin,
        Pack::Cyrillic,
        Pack::Eslav,
        Pack::Devanagari,
        Pack::Arabic,
        Pack::Korean,
        Pack::Greek,
        Pack::Thai,
        Pack::Tamil,
        Pack::Telugu,
        Pack::Tesseract(TessModel::Amharic),
        Pack::Tesseract(TessModel::Armenian),
        Pack::Tesseract(TessModel::Assamese),
        Pack::Tesseract(TessModel::Bengali),
        Pack::Tesseract(TessModel::BengaliScript),
        Pack::Tesseract(TessModel::Burmese),
        Pack::Tesseract(TessModel::Georgian),
        Pack::Tesseract(TessModel::Gujarati),
        Pack::Tesseract(TessModel::Hebrew),
        Pack::Tesseract(TessModel::Kannada),
        Pack::Tesseract(TessModel::Khmer),
        Pack::Tesseract(TessModel::Lao),
        Pack::Tesseract(TessModel::Malayalam),
        Pack::Tesseract(TessModel::Odia),
        Pack::Tesseract(TessModel::Punjabi),
        Pack::Tesseract(TessModel::Sinhala),
        Pack::Tesseract(TessModel::Tibetan),
    ];
    /// The packs listed under "OCR models".
    pub const MODELS: [Pack; 3] = [Pack::Text, Pack::Layout, Pack::Math];
    /// The language recognition packs.
    pub const LANGUAGES: [Pack; 10] = [
        Pack::Latin,
        Pack::Cyrillic,
        Pack::Eslav,
        Pack::Devanagari,
        Pack::Arabic,
        Pack::Korean,
        Pack::Greek,
        Pack::Thai,
        Pack::Tamil,
        Pack::Telugu,
    ];

    /// Text, layout and math: the packs that are not language models.
    pub fn is_core(self) -> bool {
        matches!(self, Pack::Text | Pack::Layout | Pack::Math)
    }

    /// Read by Tesseract: good on clean printed pages, weaker on poor scans
    /// and photos.
    pub fn is_basic(self) -> bool {
        matches!(self, Pack::Tesseract(_))
    }

    /// Folder of a language pack's recognition model (`inference.onnx` and `.yml`).
    pub fn recognizer_dir(self) -> Option<&'static str> {
        match self {
            Pack::Latin => Some("latin_PP-OCRv5_mobile_rec"),
            Pack::Cyrillic => Some("cyrillic_PP-OCRv5_mobile_rec"),
            Pack::Eslav => Some("eslav_PP-OCRv5_mobile_rec"),
            Pack::Devanagari => Some("devanagari_PP-OCRv5_mobile_rec"),
            Pack::Arabic => Some("arabic_PP-OCRv5_mobile_rec"),
            Pack::Korean => Some("korean_PP-OCRv5_mobile_rec"),
            Pack::Greek => Some("el_PP-OCRv5_mobile_rec"),
            Pack::Thai => Some("th_PP-OCRv5_mobile_rec"),
            Pack::Tamil => Some("ta_PP-OCRv5_mobile_rec"),
            Pack::Telugu => Some("te_PP-OCRv5_mobile_rec"),
            Pack::Text | Pack::Layout | Pack::Math | Pack::Tesseract(_) => None,
        }
    }
}

/// How a language is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanguageSupport {
    /// Read by the main text model (PP-OCRv6 small).
    BuiltIn,
    /// Needs this extra recognition pack.
    Pack(Pack),
    /// No suitable open model yet.
    Unavailable,
}

/// A language that can be chosen for OCR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Language {
    code: &'static str,
    name: &'static str,
    native: &'static str,
    support: LanguageSupport,
}

const fn lang(code: &'static str, name: &'static str, native: &'static str, support: LanguageSupport) -> Language {
    Language { code, name, native, support }
}

use LanguageSupport::{BuiltIn, Pack as P};

impl Language {
    /// Every language, grouped by how it is read.
    pub const ALL: &'static [Language] = &[
        lang("en", "English", "English", BuiltIn),
        lang("zh", "Mandarin Chinese", "中文", BuiltIn),
        lang("zh-hant", "Chinese (Traditional)", "繁體中文", BuiltIn),
        lang("ja", "Japanese", "日本語", BuiltIn),
        lang("es", "Spanish", "Español", BuiltIn),
        lang("fr", "French", "Français", BuiltIn),
        lang("pt", "Portuguese", "Português", BuiltIn),
        lang("af", "Afrikaans", "Afrikaans", P(Pack::Latin)),
        lang("sq", "Albanian", "Shqip", P(Pack::Latin)),
        lang("az", "Azerbaijani", "Azərbaycanca", P(Pack::Latin)),
        lang("eu", "Basque", "Euskara", P(Pack::Latin)),
        lang("bs", "Bosnian", "Bosanski", P(Pack::Latin)),
        lang("ca", "Catalan", "Català", P(Pack::Latin)),
        lang("hr", "Croatian", "Hrvatski", P(Pack::Latin)),
        lang("cs", "Czech", "Čeština", P(Pack::Latin)),
        lang("da", "Danish", "Dansk", P(Pack::Latin)),
        lang("nl", "Dutch", "Nederlands", P(Pack::Latin)),
        lang("et", "Estonian", "Eesti", P(Pack::Latin)),
        lang("fi", "Finnish", "Suomi", P(Pack::Latin)),
        lang("gl", "Galician", "Galego", P(Pack::Latin)),
        lang("de", "German", "Deutsch", P(Pack::Latin)),
        lang("hu", "Hungarian", "Magyar", P(Pack::Latin)),
        lang("is", "Icelandic", "Íslenska", P(Pack::Latin)),
        lang("id", "Indonesian", "Bahasa Indonesia", P(Pack::Latin)),
        lang("ga", "Irish", "Gaeilge", P(Pack::Latin)),
        lang("it", "Italian", "Italiano", P(Pack::Latin)),
        lang("ku", "Kurdish (Kurmanji)", "Kurmancî", P(Pack::Latin)),
        lang("la", "Latin", "Latina", P(Pack::Latin)),
        lang("lv", "Latvian", "Latviešu", P(Pack::Latin)),
        lang("lt", "Lithuanian", "Lietuvių", P(Pack::Latin)),
        lang("ms", "Malay", "Bahasa Melayu", P(Pack::Latin)),
        lang("mt", "Maltese", "Malti", P(Pack::Latin)),
        lang("mi", "Maori", "Te Reo Māori", P(Pack::Latin)),
        lang("no", "Norwegian", "Norsk", P(Pack::Latin)),
        lang("oc", "Occitan", "Occitan", P(Pack::Latin)),
        lang("pl", "Polish", "Polski", P(Pack::Latin)),
        lang("ro", "Romanian", "Română", P(Pack::Latin)),
        lang("sk", "Slovak", "Slovenčina", P(Pack::Latin)),
        lang("sl", "Slovenian", "Slovenščina", P(Pack::Latin)),
        lang("sw", "Swahili", "Kiswahili", P(Pack::Latin)),
        lang("sv", "Swedish", "Svenska", P(Pack::Latin)),
        lang("tl", "Tagalog", "Tagalog", P(Pack::Latin)),
        lang("tr", "Turkish", "Türkçe", P(Pack::Latin)),
        lang("uz", "Uzbek", "Oʻzbekcha", P(Pack::Latin)),
        lang("vi", "Vietnamese", "Tiếng Việt", P(Pack::Latin)),
        lang("cy", "Welsh", "Cymraeg", P(Pack::Latin)),
        lang("ru", "Russian", "Русский", P(Pack::Eslav)),
        lang("uk", "Ukrainian", "Українська", P(Pack::Eslav)),
        lang("be", "Belarusian", "Беларуская", P(Pack::Eslav)),
        lang("ba", "Bashkir", "Башҡортса", P(Pack::Cyrillic)),
        lang("bg", "Bulgarian", "Български", P(Pack::Cyrillic)),
        lang("cv", "Chuvash", "Чӑвашла", P(Pack::Cyrillic)),
        lang("kk", "Kazakh", "Қазақша", P(Pack::Cyrillic)),
        lang("ky", "Kyrgyz", "Кыргызча", P(Pack::Cyrillic)),
        lang("mk", "Macedonian", "Македонски", P(Pack::Cyrillic)),
        lang("mn", "Mongolian", "Монгол", P(Pack::Cyrillic)),
        lang("sr", "Serbian", "Српски", P(Pack::Cyrillic)),
        lang("tg", "Tajik", "Тоҷикӣ", P(Pack::Cyrillic)),
        lang("tt", "Tatar", "Татарча", P(Pack::Cyrillic)),
        lang("hi", "Hindi", "हिन्दी", P(Pack::Devanagari)),
        lang("bho", "Bhojpuri", "भोजपुरी", P(Pack::Devanagari)),
        lang("kok", "Konkani", "कोंकणी", P(Pack::Devanagari)),
        lang("mai", "Maithili", "मैथिली", P(Pack::Devanagari)),
        lang("mr", "Marathi", "मराठी", P(Pack::Devanagari)),
        lang("ne", "Nepali", "नेपाली", P(Pack::Devanagari)),
        lang("new", "Newari", "नेपाल भाषा", P(Pack::Devanagari)),
        lang("sa", "Sanskrit", "संस्कृतम्", P(Pack::Devanagari)),
        lang("ar", "Arabic", "العربية", P(Pack::Arabic)),
        lang("ps", "Pashto", "پښتو", P(Pack::Arabic)),
        lang("fa", "Persian", "فارسی", P(Pack::Arabic)),
        lang("sd", "Sindhi", "سنڌي", P(Pack::Arabic)),
        lang("ug", "Uyghur", "ئۇيغۇرچە", P(Pack::Arabic)),
        lang("ur", "Urdu", "اردو", P(Pack::Arabic)),
        lang("ko", "Korean", "한국어", P(Pack::Korean)),
        lang("el", "Greek", "Ελληνικά", P(Pack::Greek)),
        lang("th", "Thai", "ไทย", P(Pack::Thai)),
        lang("ta", "Tamil", "தமிழ்", P(Pack::Tamil)),
        lang("te", "Telugu", "తెలుగు", P(Pack::Telugu)),
        lang("am", "Amharic", "አማርኛ", P(Pack::Tesseract(TessModel::Amharic))),
        lang("hy", "Armenian", "Հայերեն", P(Pack::Tesseract(TessModel::Armenian))),
        lang("as", "Assamese", "অসমীয়া", P(Pack::Tesseract(TessModel::Assamese))),
        lang("bn", "Bengali", "বাংলা", P(Pack::Tesseract(TessModel::Bengali))),
        lang("my", "Burmese", "မြန်မာ", P(Pack::Tesseract(TessModel::Burmese))),
        lang("ka", "Georgian", "ქართული", P(Pack::Tesseract(TessModel::Georgian))),
        lang("gu", "Gujarati", "ગુજરાતી", P(Pack::Tesseract(TessModel::Gujarati))),
        lang("he", "Hebrew", "עברית", P(Pack::Tesseract(TessModel::Hebrew))),
        lang("kn", "Kannada", "ಕನ್ನಡ", P(Pack::Tesseract(TessModel::Kannada))),
        lang("km", "Khmer", "ខ្មែរ", P(Pack::Tesseract(TessModel::Khmer))),
        lang("lo", "Lao", "ລາວ", P(Pack::Tesseract(TessModel::Lao))),
        lang("ml", "Malayalam", "മലയാളം", P(Pack::Tesseract(TessModel::Malayalam))),
        lang("mni", "Manipuri", "মৈতৈলোন্", P(Pack::Tesseract(TessModel::BengaliScript))),
        lang("or", "Odia", "ଓଡ଼ିଆ", P(Pack::Tesseract(TessModel::Odia))),
        lang("pa", "Punjabi", "ਪੰਜਾਬੀ", P(Pack::Tesseract(TessModel::Punjabi))),
        lang("si", "Sinhala", "සිංහල", P(Pack::Tesseract(TessModel::Sinhala))),
        lang("bo", "Tibetan", "བོད་ཡིག", P(Pack::Tesseract(TessModel::Tibetan))),
    ];

    /// A stable key for settings files (ISO 639 where there is one).
    pub fn code(self) -> &'static str {
        self.code
    }

    pub fn name(self) -> &'static str {
        self.name
    }

    pub fn native_name(self) -> &'static str {
        self.native
    }

    pub fn support(self) -> LanguageSupport {
        self.support
    }

    /// Read by a Tesseract model: basic quality (see [`Pack::is_basic`]).
    pub fn is_basic(self) -> bool {
        matches!(self.support, LanguageSupport::Pack(pack) if pack.is_basic())
    }

    pub fn from_name(name: &str) -> Option<Language> {
        Language::ALL.iter().copied().find(|l| l.name == name)
    }

    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL.iter().copied().find(|l| l.code == code)
    }

    /// The languages a pack reads.
    pub fn read_by(pack: Pack) -> impl Iterator<Item = Language> {
        Language::ALL.iter().copied().filter(move |l| l.support == LanguageSupport::Pack(pack))
    }

    /// How well the language matches a search: `None` if it does not.
    /// Lower is better: English names that start with the query come first,
    /// then native names and codes, then other matches, then the model's name.
    pub fn search_rank(self, query: &str) -> Option<u8> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return Some(1);
        }
        let name = self.name.to_lowercase();
        let native = self.native.to_lowercase();
        if name.starts_with(&query) {
            Some(0)
        } else if native.starts_with(&query) || self.code == query {
            Some(1)
        } else if name.contains(&query) || native.contains(&query) {
            Some(2)
        } else if let LanguageSupport::Pack(pack) = self.support {
            pack_info(pack).title.to_lowercase().contains(&query).then_some(3)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ModelFile {
    /// Path under the models folder.
    pub path: &'static str,
    pub url: &'static str,
    pub size: u64,
    /// SHA-256 of the file, when the host publishes it.
    pub sha256: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct PackInfo {
    pub pack: Pack,
    pub title: &'static str,
    pub models: &'static str,
    pub files: &'static [ModelFile],
}

impl PackInfo {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

const TEXT_FILES: &[ModelFile] = &[
    ModelFile {
        path: "PP-OCRv6_small_det/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_det_onnx/resolve/28fe5895c24fd108c19eb3e8479f4ab385fbfc62/inference.onnx",
        size: 9_880_512,
        sha256: Some("d73e0058b7a8086bbd57f3d10b8bcd4ff95363f67e06e2762b5e814fe9c9410e"),
    },
    ModelFile {
        path: "PP-OCRv6_small_det/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_det_onnx/resolve/28fe5895c24fd108c19eb3e8479f4ab385fbfc62/inference.yml",
        size: 885,
        sha256: None,
    },
    ModelFile {
        path: "PP-OCRv6_small_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx/resolve/b8f84f0b80c529de40b4fbb3544b84fa7233a513/inference.onnx",
        size: 21_159_378,
        sha256: Some("5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634"),
    },
    ModelFile {
        path: "PP-OCRv6_small_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx/resolve/b8f84f0b80c529de40b4fbb3544b84fa7233a513/inference.yml",
        size: 150_579,
        sha256: None,
    },
];

const LAYOUT_FILES: &[ModelFile] = &[
    ModelFile {
        path: "PP-DocLayout_plus-L/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/PP-DocLayout_plus-L_onnx/resolve/feb74619326f634e0e883218598096a3733ad9f7/inference.onnx",
        size: 129_736_329,
        sha256: Some("77afb2caa74dd13240d087d2eced91d7fcd2caebd16006a0a66162fc8707ff0e"),
    },
    ModelFile {
        path: "PP-DocLayout_plus-L/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/PP-DocLayout_plus-L_onnx/resolve/feb74619326f634e0e883218598096a3733ad9f7/inference.yml",
        size: 1_838,
        sha256: None,
    },
    ModelFile {
        path: "SLANet_plus/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/SLANet_plus_onnx/resolve/7dbe640e127602bf506815e822c09758de73c482/inference.onnx",
        size: 7_782_138,
        sha256: Some("7790c0c13ce064782c9d22ebeb16b4da8216f83d3ba576da962c106ef58386da"),
    },
    ModelFile {
        path: "SLANet_plus/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/SLANet_plus_onnx/resolve/7dbe640e127602bf506815e822c09758de73c482/inference.yml",
        size: 2_035,
        sha256: None,
    },
];

const MATH_FILES: &[ModelFile] = &[
    ModelFile {
        path: "pix2text-mfr-1.5/encoder_model.onnx",
        url: "https://huggingface.co/breezedeus/pix2text-mfr-1.5/resolve/1cef9f0bdcd6a4c63df7de1311fb0894593340cc/encoder_model.onnx",
        size: 87_510_770,
        sha256: Some("080a3f660f08bc9ebcacdd96e34be6b6400f8c7e62d7cd0dd8251badc37f610b"),
    },
    ModelFile {
        path: "pix2text-mfr-1.5/decoder_model.onnx",
        url: "https://huggingface.co/breezedeus/pix2text-mfr-1.5/resolve/1cef9f0bdcd6a4c63df7de1311fb0894593340cc/decoder_model.onnx",
        size: 32_026_253,
        sha256: Some("917deb98e91a0453c5f234f58a0f32f9fb037de8527c7eb4ed394daf9e692f2a"),
    },
    ModelFile {
        path: "pix2text-mfr-1.5/tokenizer.json",
        url: "https://huggingface.co/breezedeus/pix2text-mfr-1.5/resolve/1cef9f0bdcd6a4c63df7de1311fb0894593340cc/tokenizer.json",
        size: 113_168,
        sha256: None,
    },
];

const DEVANAGARI_FILES: &[ModelFile] = &[
    ModelFile {
        path: "devanagari_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/devanagari_PP-OCRv5_mobile_rec_onnx/resolve/251aec19e36739540d35e2cc943f6aa7503b98e5/inference.onnx",
        size: 7_912_311,
        sha256: Some("cb789212ce96c69d3e74728ae4309d179281d68cb3945d0616b67cafab41c986"),
    },
    ModelFile {
        path: "devanagari_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/devanagari_PP-OCRv5_mobile_rec_onnx/resolve/251aec19e36739540d35e2cc943f6aa7503b98e5/inference.yml",
        size: 5_027,
        sha256: None,
    },
];

const ARABIC_FILES: &[ModelFile] = &[
    ModelFile {
        path: "arabic_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/arabic_PP-OCRv5_mobile_rec_onnx/resolve/14aaedcd75825982689ecf5cd64ab33ee083215a/inference.onnx",
        size: 7_998_947,
        sha256: Some("799113ebf267fbe742deb99eb36e8d42c9ddc5291ceacf92add41b4d52a59110"),
    },
    ModelFile {
        path: "arabic_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/arabic_PP-OCRv5_mobile_rec_onnx/resolve/14aaedcd75825982689ecf5cd64ab33ee083215a/inference.yml",
        size: 6_165,
        sha256: None,
    },
];

const ESLAV_FILES: &[ModelFile] = &[
    ModelFile {
        path: "eslav_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/eslav_PP-OCRv5_mobile_rec_onnx/resolve/9a32171fc5718746875e1a261818884517975013/inference.onnx",
        size: 7_887_627,
        sha256: Some("b3018ef2b09a0250b6e0c8e871c927098363e5fd4df890cc68e8358eb0aaf1bd"),
    },
    ModelFile {
        path: "eslav_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/eslav_PP-OCRv5_mobile_rec_onnx/resolve/9a32171fc5718746875e1a261818884517975013/inference.yml",
        size: 4_538,
        sha256: None,
    },
];

const LATIN_FILES: &[ModelFile] = &[
    ModelFile {
        path: "latin_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/latin_PP-OCRv5_mobile_rec_onnx/resolve/89d3a50e2c27e2e7cceeab0e944c25c807d5db4f/inference.onnx",
        size: 8_042_023,
        sha256: Some("7888113072263cb471b93f66dd5e2ad70548dc526fa1ace760d0d973dd121498"),
    },
    ModelFile {
        path: "latin_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/latin_PP-OCRv5_mobile_rec_onnx/resolve/89d3a50e2c27e2e7cceeab0e944c25c807d5db4f/inference.yml",
        size: 6_817,
        sha256: None,
    },
];

const CYRILLIC_FILES: &[ModelFile] = &[
    ModelFile {
        path: "cyrillic_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/cyrillic_PP-OCRv5_mobile_rec_onnx/resolve/2cef88145434beb8afa9dd82d77d799eb1ad7b29/inference.onnx",
        size: 8_048_799,
        sha256: Some("5371ee1ddaa7983cc62d0818d99e982b6804638c85e4f960d59a574094e172e5"),
    },
    ModelFile {
        path: "cyrillic_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/cyrillic_PP-OCRv5_mobile_rec_onnx/resolve/2cef88145434beb8afa9dd82d77d799eb1ad7b29/inference.yml",
        size: 6_991,
        sha256: None,
    },
];

const KOREAN_FILES: &[ModelFile] = &[
    ModelFile {
        path: "korean_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/korean_PP-OCRv5_mobile_rec_onnx/resolve/5c6f574b8e2230adf4287b33e736d71b9fabd28e/inference.onnx",
        size: 13_418_787,
        sha256: Some("92f0b7785e64fc9090106a241cf4c1eb97472824558272751b88a2a4476d3a08"),
    },
    ModelFile {
        path: "korean_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/korean_PP-OCRv5_mobile_rec_onnx/resolve/5c6f574b8e2230adf4287b33e736d71b9fabd28e/inference.yml",
        size: 96_039,
        sha256: None,
    },
];

const EL_FILES: &[ModelFile] = &[
    ModelFile {
        path: "el_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/el_PP-OCRv5_mobile_rec_onnx/resolve/8152b89d2ee0e1d4c92decab75fe75e5e3d836b6/inference.onnx",
        size: 7_808_735,
        sha256: Some("2acf17fcaea2bc81b878e311e6263b8885f48bb03796f75f9f30ed3242bbaa6d"),
    },
    ModelFile {
        path: "el_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/el_PP-OCRv5_mobile_rec_onnx/resolve/8152b89d2ee0e1d4c92decab75fe75e5e3d836b6/inference.yml",
        size: 3_317,
        sha256: None,
    },
];

const TH_FILES: &[ModelFile] = &[
    ModelFile {
        path: "th_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/th_PP-OCRv5_mobile_rec_onnx/resolve/1d4adbbafb1034a2fd6618498575b81ea7b69f69/inference.onnx",
        size: 7_891_015,
        sha256: Some("27618be66018f8598ac0a526a593f9f1cebf794e7eded93428e8fb016e537f5f"),
    },
    ModelFile {
        path: "th_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/th_PP-OCRv5_mobile_rec_onnx/resolve/1d4adbbafb1034a2fd6618498575b81ea7b69f69/inference.yml",
        size: 4_667,
        sha256: None,
    },
];

const TA_FILES: &[ModelFile] = &[
    ModelFile {
        path: "ta_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/ta_PP-OCRv5_mobile_rec_onnx/resolve/0db89798af0d5218fad9ea7ace0557526e9077f1/inference.onnx",
        size: 7_885_691,
        sha256: Some("c6d2b682d2a0ea4cb1fccdba295976f93fd439964d16cdc666cadef531accbee"),
    },
    ModelFile {
        path: "ta_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/ta_PP-OCRv5_mobile_rec_onnx/resolve/0db89798af0d5218fad9ea7ace0557526e9077f1/inference.yml",
        size: 4_579,
        sha256: None,
    },
];

const TE_FILES: &[ModelFile] = &[
    ModelFile {
        path: "te_PP-OCRv5_mobile_rec/inference.onnx",
        url: "https://huggingface.co/PaddlePaddle/te_PP-OCRv5_mobile_rec_onnx/resolve/f1197c83430241c58c64b0952b3a80366d04eeba/inference.onnx",
        size: 7_898_759,
        sha256: Some("8238bfc46d4cffe720ed6706e3842802467343497428693ff2bfb4e6b3caa36b"),
    },
    ModelFile {
        path: "te_PP-OCRv5_mobile_rec/inference.yml",
        url: "https://huggingface.co/PaddlePaddle/te_PP-OCRv5_mobile_rec_onnx/resolve/f1197c83430241c58c64b0952b3a80366d04eeba/inference.yml",
        size: 4_795,
        sha256: None,
    },
];

const TESS_FILES: [ModelFile; 17] = [
    ModelFile {
        path: "tessdata_best/amh.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/amh.traineddata",
        size: 8_389_639,
        sha256: Some("e29d8041115f924c8fb0ad11c42034fa0f5d76cd974903b56816e06e73767974"),
    },
    ModelFile {
        path: "tessdata_best/hye.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/hye.traineddata",
        size: 6_372_242,
        sha256: Some("ca46afdca95b5436e9510fd2fc59aff45c306132433a4267eed2bd422cdd29f4"),
    },
    ModelFile {
        path: "tessdata_best/asm.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/asm.traineddata",
        size: 11_315_350,
        sha256: Some("7ee579ad079e30566e856dfe7fc5ce0724f3625e69025cc88c785237172d9308"),
    },
    ModelFile {
        path: "tessdata_best/ben.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/ben.traineddata",
        size: 11_045_427,
        sha256: Some("1cd0129288d1f74f6661c35e638e487bd146a66bb732ecd9e011e48dcb0df623"),
    },
    ModelFile {
        path: "tessdata_best/script/Bengali.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/script/Bengali.traineddata",
        size: 16_711_376,
        sha256: Some("16572fe14fec083b480a844fb1679ee581e1d8517b5d8c36d0bba2e09d720d6a"),
    },
    ModelFile {
        path: "tessdata_best/mya.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/mya.traineddata",
        size: 14_971_060,
        sha256: Some("629dc3ab7adf4321f329d99f8c737d920308df7519734e36277b773c24df0699"),
    },
    ModelFile {
        path: "tessdata_best/kat.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/kat.traineddata",
        size: 4_487_336,
        sha256: Some("557f48b753fdbbee2c77d83bae2542af249f915be6cf80883892a579ea2a81db"),
    },
    ModelFile {
        path: "tessdata_best/guj.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/guj.traineddata",
        size: 8_515_761,
        sha256: Some("8cbb1d139b63434b9e1154a3b51930a74ec1c9a6251b95d86d74d7f1cd706ed6"),
    },
    ModelFile {
        path: "tessdata_best/heb.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/heb.traineddata",
        size: 3_704_077,
        sha256: Some("dbaa827aea6bc21215638447f17783a1004987c2d0bf5573d111fee397abdae5"),
    },
    ModelFile {
        path: "tessdata_best/kan.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/kan.traineddata",
        size: 10_233_763,
        sha256: Some("6f195e0f33f0ec5118c97eff777ed70ac453d67c32bf06a43f79dab875f8ebfe"),
    },
    ModelFile {
        path: "tessdata_best/khm.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/khm.traineddata",
        size: 8_104_332,
        sha256: Some("3d2d975e67a319bf1cd67626b12fdebc1e417a4ebef9c9afee01d9927b512815"),
    },
    ModelFile {
        path: "tessdata_best/lao.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/lao.traineddata",
        size: 13_532_551,
        sha256: Some("12680f24af571909d69f0dd0151ecdf657a98f000c0ca011c11f8f9dc2bf69b7"),
    },
    ModelFile {
        path: "tessdata_best/mal.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/mal.traineddata",
        size: 12_524_967,
        sha256: Some("b4a8b1b2fd8c5754aa0f543568626aad514d94a6c1e138ef0bf1a329aa189ef0"),
    },
    ModelFile {
        path: "tessdata_best/ori.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/ori.traineddata",
        size: 8_110_602,
        sha256: Some("90dfe91cea0b25cf96b2bb283905ba1452534776df3f00d47530939d56339534"),
    },
    ModelFile {
        path: "tessdata_best/pan.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/pan.traineddata",
        size: 11_893_154,
        sha256: Some("6971b1f5c4094da3d73cd13bc79429de912a31919330324556a26e3b4802b905"),
    },
    ModelFile {
        path: "tessdata_best/sin.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/sin.traineddata",
        size: 8_282_713,
        sha256: Some("1d95b36e935c8c12cc890684fad15bd3ad8d904c3a6ffa2fccb81658eabd8454"),
    },
    ModelFile {
        path: "tessdata_best/bod.traineddata",
        url: "https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/e12c65a915945e4c28e237a9b52bc4a8f39a0cec/bod.traineddata",
        size: 8_623_846,
        sha256: Some("7b086e5d13fe9f04b873cfd0f71586717307cbbbe5eefb72a1d7a75d7fcf9da4"),
    },
];

/// Tesseract packs, in the order of [`TessModel::ALL`].
const TESS_PACKS: [PackInfo; 17] = [
    PackInfo {
        pack: Pack::Tesseract(TessModel::Amharic),
        title: "Tesseract model",
        models: "tessdata_best amh",
        files: std::slice::from_ref(&TESS_FILES[0]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Armenian),
        title: "Tesseract model",
        models: "tessdata_best hye",
        files: std::slice::from_ref(&TESS_FILES[1]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Assamese),
        title: "Tesseract model",
        models: "tessdata_best asm",
        files: std::slice::from_ref(&TESS_FILES[2]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Bengali),
        title: "Tesseract model",
        models: "tessdata_best ben",
        files: std::slice::from_ref(&TESS_FILES[3]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::BengaliScript),
        title: "Tesseract model",
        models: "tessdata_best script/Bengali",
        files: std::slice::from_ref(&TESS_FILES[4]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Burmese),
        title: "Tesseract model",
        models: "tessdata_best mya",
        files: std::slice::from_ref(&TESS_FILES[5]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Georgian),
        title: "Tesseract model",
        models: "tessdata_best kat",
        files: std::slice::from_ref(&TESS_FILES[6]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Gujarati),
        title: "Tesseract model",
        models: "tessdata_best guj",
        files: std::slice::from_ref(&TESS_FILES[7]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Hebrew),
        title: "Tesseract model",
        models: "tessdata_best heb",
        files: std::slice::from_ref(&TESS_FILES[8]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Kannada),
        title: "Tesseract model",
        models: "tessdata_best kan",
        files: std::slice::from_ref(&TESS_FILES[9]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Khmer),
        title: "Tesseract model",
        models: "tessdata_best khm",
        files: std::slice::from_ref(&TESS_FILES[10]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Lao),
        title: "Tesseract model",
        models: "tessdata_best lao",
        files: std::slice::from_ref(&TESS_FILES[11]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Malayalam),
        title: "Tesseract model",
        models: "tessdata_best mal",
        files: std::slice::from_ref(&TESS_FILES[12]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Odia),
        title: "Tesseract model",
        models: "tessdata_best ori",
        files: std::slice::from_ref(&TESS_FILES[13]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Punjabi),
        title: "Tesseract model",
        models: "tessdata_best pan",
        files: std::slice::from_ref(&TESS_FILES[14]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Sinhala),
        title: "Tesseract model",
        models: "tessdata_best sin",
        files: std::slice::from_ref(&TESS_FILES[15]),
    },
    PackInfo {
        pack: Pack::Tesseract(TessModel::Tibetan),
        title: "Tesseract model",
        models: "tessdata_best bod",
        files: std::slice::from_ref(&TESS_FILES[16]),
    },
];

pub const PACKS: [PackInfo; 13] = [
    PackInfo { pack: Pack::Text, title: "Text recognition", models: "PP-OCRv6 small", files: TEXT_FILES },
    PackInfo {
        pack: Pack::Layout,
        title: "Layout and tables",
        models: "PP-DocLayout_plus-L, SLANet_plus",
        files: LAYOUT_FILES,
    },
    PackInfo { pack: Pack::Math, title: "Math formulas", models: "pix2text-mfr 1.5", files: MATH_FILES },
    PackInfo { pack: Pack::Latin, title: "Latin model", models: "latin PP-OCRv5", files: LATIN_FILES },
    PackInfo { pack: Pack::Cyrillic, title: "Cyrillic model", models: "cyrillic PP-OCRv5", files: CYRILLIC_FILES },
    PackInfo { pack: Pack::Eslav, title: "East Slavic model", models: "eslav PP-OCRv5", files: ESLAV_FILES },
    PackInfo {
        pack: Pack::Devanagari,
        title: "Devanagari model",
        models: "devanagari PP-OCRv5",
        files: DEVANAGARI_FILES,
    },
    PackInfo { pack: Pack::Arabic, title: "Arabic model", models: "arabic PP-OCRv5", files: ARABIC_FILES },
    PackInfo { pack: Pack::Korean, title: "Korean model", models: "korean PP-OCRv5", files: KOREAN_FILES },
    PackInfo { pack: Pack::Greek, title: "Greek model", models: "el PP-OCRv5", files: EL_FILES },
    PackInfo { pack: Pack::Thai, title: "Thai model", models: "th PP-OCRv5", files: TH_FILES },
    PackInfo { pack: Pack::Tamil, title: "Tamil model", models: "ta PP-OCRv5", files: TA_FILES },
    PackInfo { pack: Pack::Telugu, title: "Telugu model", models: "te PP-OCRv5", files: TE_FILES },
];

pub fn pack_info(pack: Pack) -> &'static PackInfo {
    PACKS.iter().chain(TESS_PACKS.iter()).find(|p| p.pack == pack).expect("every pack is listed")
}

/// Where models are stored: `PDFTOMD_MODELS_DIR`, else `%LOCALAPPDATA%\PDF2MD\models`.
pub fn models_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PDFTOMD_MODELS_DIR") {
        return PathBuf::from(dir);
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("PDF2MD").join("models")
}

/// A pack counts as installed when every file is present with the right size.
pub fn is_installed(dir: &Path, pack: Pack) -> bool {
    pack_info(pack).files.iter().all(|f| std::fs::metadata(dir.join(f.path)).is_ok_and(|m| m.len() == f.size))
}

pub fn installed_packs(dir: &Path) -> Vec<Pack> {
    Pack::ALL.into_iter().filter(|p| is_installed(dir, *p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_consistent() {
        for pack in Pack::ALL {
            let info = pack_info(pack);
            assert_eq!(info.pack, pack);
            assert!(!info.files.is_empty());
            for f in info.files {
                assert!(
                    f.url.starts_with("https://huggingface.co/")
                        || f.url.starts_with("https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/"),
                    "{}",
                    f.url
                );
                assert!(f.url.ends_with(f.path.rsplit('/').next().unwrap()), "{}", f.url);
                assert!(f.size > 0);
                if let Some(h) = f.sha256 {
                    assert_eq!(h.len(), 64);
                }
            }
        }
        assert!(pack_info(Pack::Text).size() < 40_000_000);
    }

    #[test]
    fn every_language_has_a_way_to_be_read() {
        for &lang in Language::ALL {
            assert_eq!(Language::from_code(lang.code()), Some(lang), "duplicate code {}", lang.code());
            if let LanguageSupport::Pack(pack) = lang.support() {
                let dir = match pack {
                    Pack::Tesseract(_) => "tessdata_best",
                    _ => pack.recognizer_dir().expect("language packs have a folder"),
                };
                assert!(pack_info(pack).files.iter().all(|f| f.path.starts_with(dir)), "{lang:?}");
            }
        }
        let support = |code| Language::from_code(code).unwrap().support();
        assert_eq!(support("bn"), LanguageSupport::Pack(Pack::Tesseract(TessModel::Bengali)));
        assert!(Pack::Tesseract(TessModel::Bengali).is_basic() && !Pack::Latin.is_basic());
        assert_eq!(Language::from_name("Odia").map(Language::code), Some("or"));
        assert!(Language::from_code("ml").unwrap().is_basic());
        assert!(!Language::from_code("hi").unwrap().is_basic());
        assert!(Pack::ALL.iter().filter(|p| p.is_core()).count() == 3);
        assert_eq!(support("ur"), LanguageSupport::Pack(Pack::Arabic));
        assert_eq!(support("de"), LanguageSupport::Pack(Pack::Latin));
        for pack in Pack::LANGUAGES.into_iter().chain(TessModel::ALL.map(Pack::Tesseract)) {
            assert!(Language::read_by(pack).count() > 0, "{pack:?} reads no language");
        }
        assert!(Language::ALL.iter().all(|l| l.support() != LanguageSupport::Unavailable));
    }

    #[test]
    fn search_finds_languages_by_name_native_name_and_model() {
        let find = |q: &str| {
            let mut hits: Vec<_> =
                Language::ALL.iter().filter_map(|l| l.search_rank(q).map(|r| (r, l.name()))).collect();
            hits.sort();
            hits.into_iter().map(|(_, n)| n).collect::<Vec<_>>()
        };
        assert_eq!(find("beng"), ["Bengali"]);
        assert_eq!(find("मराठी"), ["Marathi"]);
        assert_eq!(find("ma")[0..3], ["Macedonian", "Maithili", "Malay"]);
        assert!(find("ma").iter().position(|n| *n == "Hungarian") > find("ma").iter().position(|n| *n == "Marathi"));
        assert!(find("cyrillic").contains(&"Kazakh"));
        assert!(find("zzz").is_empty());
        assert_eq!(find("").len(), Language::ALL.len());
    }

    #[test]
    fn missing_pack_is_not_installed() {
        let dir = std::env::temp_dir().join("pdftomd-no-models-here");
        assert!(!is_installed(&dir, Pack::Text));
        assert!(installed_packs(&dir).is_empty());
    }
}
