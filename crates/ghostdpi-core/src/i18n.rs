#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Tr,
    En,
}

impl Lang {
    pub fn resolve(pref: &str) -> Self {
        match pref.trim().to_ascii_lowercase().as_str() {
            "tr" => Self::Tr,
            "en" => Self::En,
            _ => Self::system_default(),
        }
    }

    pub fn system_default() -> Self {
        #[cfg(windows)]
        unsafe {
            // Primary language ID for Turkish is 0x1F (LANG_TURKISH).
            let lang_id = windows_sys::Win32::Globalization::GetUserDefaultUILanguage();
            if (lang_id & 0x03FF) == 0x1F {
                return Self::Tr;
            }
        }
        Self::En
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Tr => "tr",
            Self::En => "en",
        }
    }

    pub fn is_tr(self) -> bool {
        matches!(self, Self::Tr)
    }
}
