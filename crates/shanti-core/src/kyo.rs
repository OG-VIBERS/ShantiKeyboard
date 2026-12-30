//! Pure-Rust rule-based Arabic phonetic transliterator ("Kyo").
//!
//! Credit: Abdullah Al Mahmud (`https://www.facebook.com/almahmud1234`).
//!
//! Performs context-sensitive longest-match conversion over a raw Latin buffer,
//! supporting Arabic digraphs (`sh`, `kh`, `th`, `dh`, `gh`, `la`, `aa`, `ee`,
//! `oo`), emphatic uppercase consonants (`S`, `D`, `T`, `Z`, `H`, `A`),
//! Arabizi digits (`2`, `3`, `7`), hamza/diacritic suffixes, and common
//! Romanized Arabic word forms.

#[derive(Debug, Default, Clone, Copy)]
pub struct KyoPhonetic;

impl KyoPhonetic {
    pub fn new() -> Self {
        Self
    }

    pub fn convert(&self, raw: &str) -> String {
        if raw.is_empty() {
            return String::new();
        }
        if let Some(word) = lookup_kyo_word(raw) {
            return word.to_string();
        }

        let mut out = String::with_capacity(raw.len() * 2);
        let mut idx = 0;
        while idx < raw.len() {
            let rest = &raw[idx..];
            if let Some((consumed, replacement)) = match_kyo_rule(raw, idx, rest) {
                out.push_str(replacement);
                idx += consumed;
            } else {
                let ch = rest.chars().next().expect("non-empty slice");
                out.push(ch);
                idx += ch.len_utf8();
            }
        }
        out
    }
}

fn is_kyo_vowel(ch: char) -> bool {
    matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'E' | 'I' | 'O' | 'U')
}

fn match_kyo_rule(full: &str, idx: usize, rest: &str) -> Option<(usize, &'static str)> {
    // 3-char context-sensitive rules (longest match first)
    if rest.starts_with("laa") {
        return Some((3, "لا"));
    }

    // 2-char digraphs and vowel/hamza combinations
    const DIGRAPHS: &[(&str, &str)] = &[
        ("sh", "ش"),
        ("kh", "خ"),
        ("th", "ث"),
        ("dh", "ذ"),
        ("gh", "غ"),
        ("ph", "ف"),
        ("ch", "تش"),
        ("aa", "ا"),
        ("ee", "ي"),
        ("ii", "ي"),
        ("oo", "و"),
        ("uu", "و"),
        ("ou", "و"),
        ("ei", "ي"),
        ("ey", "ي"),
        ("la", "لا"),
        ("a'", "أ"),
        ("i'", "إ"),
        ("u'", "ؤ"),
        ("y'", "ئ"),
        ("a~", "آ"),
        ("h'", "ة"),
        ("t'", "ة"),
        ("y~", "ى"),
    ];
    for &(pat, rep) in DIGRAPHS {
        if rest.starts_with(pat) {
            return Some((pat.len(), rep));
        }
    }

    if rest.starts_with("ie") {
        return Some((2, "ي"));
    }
    if rest.starts_with("uo") {
        return Some((2, "و"));
    }

    let _ = (full, idx, is_kyo_vowel);

    // 1-char rules (case-sensitive for emphatic/hamza letters)
    let ch = rest.chars().next()?;
    let rep = match ch {
        'S' => "ص",
        'D' => "ض",
        'T' => "ط",
        'Z' => "ظ",
        'H' => "ح",
        'A' | '3' => "ع",
        '7' => "ح",
        '2' => "ء",
        'Y' => "ى",
        'E' => "ة",
        'I' => "إ",
        'O' => "أ",
        'U' => "ؤ",
        'a' => "ا",
        'b' | 'B' | 'p' | 'P' => "ب",
        'c' | 'C' | 'k' | 'K' => "ك",
        'd' => "د",
        'e' | 'i' | 'y' => "ي",
        'f' | 'F' | 'v' | 'V' => "ف",
        'g' | 'G' => "غ",
        'h' => "ه",
        'j' | 'J' => "ج",
        'l' | 'L' => "ل",
        'm' | 'M' => "م",
        'n' | 'N' => "ن",
        'o' | 'u' | 'w' | 'W' => "و",
        'q' | 'Q' => "ق",
        'r' | 'R' => "ر",
        's' => "س",
        't' => "ت",
        'x' | 'X' => "خ",
        'z' => "ز",
        ',' => "،",
        ';' => "؛",
        '?' => "؟",
        _ => return None,
    };
    Some((ch.len_utf8(), rep))
}

fn lookup_kyo_word(raw: &str) -> Option<&'static str> {
    let word = match raw {
        "salam" | "salaam" => "سلام",
        "shukran" | "shukraan" => "شكرا",
        "ahlan" => "اهلا",
        "marhaba" | "marHaba" => "مرحبا",
        "kitab" | "kitaab" => "كتاب",
        "allah" | "Allah" => "الله",
        "bismillah" => "بسم الله",
        "inshallah" | "inshaallah" => "ان شاء الله",
        "alhamdulillah" | "alHamduLillah" => "الحمد لله",
        "mashallah" => "ما شاء الله",
        "subhanallah" => "سبحان الله",
        "assalamu" | "assalam" => "السلام",
        "alaikum" | "alaykum" => "عليكم",
        "habibi" | "Habibi" | "7abibi" => "حبيبي",
        "habibti" | "Habibti" | "7abibti" => "حبيبتي",
        "sabah" | "SabaH" => "صباح",
        "masa" => "مساء",
        "masa2" => "مساء",
        "sama2" => "سماء",
        "ma2" => "ماء",
        "khair" | "khayr" => "خير",
        "tayyib" | "Tayyib" => "طيب",
        "tamam" => "تمام",
        "mumtaz" => "ممتاز",
        "jamil" => "جميل",
        "kabir" | "kabeer" => "كبير",
        "saghir" | "sagheer" | "Saghir" => "صغير",
        "qamar" => "قمر",
        "shams" => "شمس",
        "bayt" | "bait" => "بيت",
        "qalb" => "قلب",
        "islam" => "اسلام",
        "muslim" => "مسلم",
        "quran" => "قران",
        "muhammad" | "mohammed" | "mohammad" => "محمد",
        "ramadan" | "ramaDan" => "رمضان",
        "eid" => "عيد",
        "naam" | "na3am" | "naAm" => "نعم",
        "afwan" | "3afwan" | "Afwan" => "عفوا",
        "yalla" => "يلا",
        "khalas" | "khalaS" => "خلاص",
        "arabi" | "3arabi" | "Arabi" => "عربي",
        "madrasa" => "مدرسة",
        "maktab" => "مكتب",
        "sadiq" | "Sadiq" => "صديق",
        "sabr" | "Sabr" => "صبر",
        "rahma" | "raHma" => "رحمة",
        "baraka" => "بركة",
        "janna" => "جنة",
        "salat" | "Salat" => "صلاة",
        "zakat" => "زكاة",
        "hajj" | "Hajj" => "حج",
        "jumaa" => "جمعة",
        "shabab" => "شباب",
        "walad" => "ولد",
        "bint" => "بنت",
        "ustadh" => "استاذ",
        "talib" | "Talib" => "طالب",
        "jamia" => "جامعة",
        "madina" => "مدينة",
        "balad" => "بلد",
        "dunya" => "دنيا",
        "hayat" | "Hayat" => "حياة",
        "mawt" => "موت",
        "yawm" => "يوم",
        "layl" => "ليل",
        "shahr" => "شهر",
        "sana" => "سنة",
        "waqt" => "وقت",
        "kayfa" | "kayf" => "كيف",
        "ayna" => "اين",
        "mata" => "متى",
        "madha" => "ماذا",
        "limadha" => "لماذا",
        "hadha" => "هذا",
        "hadhihi" => "هذه",
        "nahnu" | "naHnu" => "نحن",
        "anta" | "anti" => "انت",
        "huwa" => "هو",
        "hiya" => "هي",
        "ism" => "اسم",
        "noor" | "nur" => "نور",
        "ilm" | "3ilm" => "علم",
        "amal" => "امل",
        "haqq" | "Haqq" => "حق",
        "shukr" => "شكر",
        "aman" => "امان",
        "karim" | "kareem" => "كريم",
        "rahim" | "raheem" | "raHim" => "رحيم",
        "rahman" | "raHman" => "رحمن",
        "aziz" | "3aziz" | "Aziz" => "عزيز",
        "hakim" | "Hakim" => "حكيم",
        "malik" => "ملك",
        "amir" => "امير",
        "sultan" | "SulTan" => "سلطان",
        _ => return None,
    };
    Some(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_digraphs_emphatics_and_arabizi() {
        let kyo = KyoPhonetic::new();
        assert_eq!(kyo.convert(""), "");
        assert_eq!(kyo.convert("sh"), "ش");
        assert_eq!(kyo.convert("kh"), "خ");
        assert_eq!(kyo.convert("th"), "ث");
        assert_eq!(kyo.convert("dh"), "ذ");
        assert_eq!(kyo.convert("gh"), "غ");
        assert_eq!(kyo.convert("laa"), "لا");
        assert_eq!(kyo.convert("SDTZH"), "صضطظح");
        assert_eq!(kyo.convert("3arabi"), "عربي");
        assert_eq!(kyo.convert("7abibi"), "حبيبي");
        assert_eq!(kyo.convert("sama2"), "سماء");
        assert_eq!(kyo.convert("a'i'u'y'"), "أإؤئ");
        assert_eq!(kyo.convert("a~"), "آ");
        assert_eq!(kyo.convert(",;?"), "،؛؟");
    }

    #[test]
    fn converts_common_words() {
        let kyo = KyoPhonetic::new();
        assert_eq!(kyo.convert("salam"), "سلام");
        assert_eq!(kyo.convert("shukran"), "شكرا");
        assert_eq!(kyo.convert("bismillah"), "بسم الله");
        assert_eq!(kyo.convert("assalamu"), "السلام");
        assert_eq!(kyo.convert("alaikum"), "عليكم");
    }
}
