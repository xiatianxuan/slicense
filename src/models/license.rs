use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum LicenseType {
    Mit,
    Apache2,
    Bsd2,
    Bsd3,
    Gpl2,
    Gpl3,
    Lgpl2,
    Lgpl3,
    Agpl3,
    Mpl2,
    Unlicense,
    Isc,
    Zlib,
    Cc01,
    Bsl10,
    Custom(String),
}

impl LicenseType {
    pub fn from_str(s: &str) -> Self {
        let upper = s.to_uppercase();
        let normalized = upper
            .replace("-ONLY", "")
            .replace("-OR-LATER", "")
            .trim_end_matches('+')
            .to_string();
        match normalized.as_str() {
            "MIT" | "MIT-0" => LicenseType::Mit,
            "APACHE-2.0" | "APACHE2" | "APACHE 2.0" => LicenseType::Apache2,
            "BSD-2-CLAUSE" | "BSD2" => LicenseType::Bsd2,
            "BSD-3-CLAUSE" | "BSD3" | "BSD-3-CLAUSE-LBNL" => LicenseType::Bsd3,
            "GPL-2.0" | "GPL2" => LicenseType::Gpl2,
            "GPL-3.0" | "GPL3" => LicenseType::Gpl3,
            "LGPL-2.1" | "LGPL2" | "LGPL-2.0" => LicenseType::Lgpl2,
            "LGPL-3.0" | "LGPL3" => LicenseType::Lgpl3,
            "MPL-2.0" | "MPL2" => LicenseType::Mpl2,
            "UNLICENSE" | "THE UNLICENSE" => LicenseType::Unlicense,
            "ISC" => LicenseType::Isc,
            "ZLIB" | "ZLIB/LIBPNG" => LicenseType::Zlib,
            "AGPL-3.0" | "AGPL3" | "AGPL-3" => LicenseType::Agpl3,
            "CC0-1.0" | "CC0" => LicenseType::Cc01,
            "BSL-1.0" | "BOOST" => LicenseType::Bsl10,
            "0BSD" => LicenseType::Custom("0BSD".to_string()),
            _ => LicenseType::Custom(s.to_string()),
        }
    }

    pub fn is_copyleft(&self) -> bool {
        matches!(
            self,
            LicenseType::Gpl2
                | LicenseType::Gpl3
                | LicenseType::Lgpl2
                | LicenseType::Lgpl3
                | LicenseType::Agpl3
                | LicenseType::Mpl2
        )
    }

    pub fn is_permissive(&self) -> bool {
        !self.is_copyleft()
    }
}

impl fmt::Display for LicenseType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LicenseType::Mit => write!(f, "MIT"),
            LicenseType::Apache2 => write!(f, "Apache-2.0"),
            LicenseType::Bsd2 => write!(f, "BSD-2-Clause"),
            LicenseType::Bsd3 => write!(f, "BSD-3-Clause"),
            LicenseType::Gpl2 => write!(f, "GPL-2.0"),
            LicenseType::Gpl3 => write!(f, "GPL-3.0"),
            LicenseType::Lgpl2 => write!(f, "LGPL-2.1"),
            LicenseType::Lgpl3 => write!(f, "LGPL-3.0"),
            LicenseType::Agpl3 => write!(f, "AGPL-3.0"),
            LicenseType::Mpl2 => write!(f, "MPL-2.0"),
            LicenseType::Unlicense => write!(f, "Unlicense"),
            LicenseType::Isc => write!(f, "ISC"),
            LicenseType::Zlib => write!(f, "Zlib"),
            LicenseType::Cc01 => write!(f, "CC0-1.0"),
            LicenseType::Bsl10 => write!(f, "BSL-1.0"),
            LicenseType::Custom(s) => write!(f, "{}", s),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct License {
    pub license_type: LicenseType,
    pub name: String,
    pub template: String,
    pub url: String,
}

#[allow(dead_code)]
impl License {
    pub fn get_template(&self) -> &str {
        &self.template
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct LicenseCompatibility {
    pub license1: LicenseType,
    pub license2: LicenseType,
    pub compatible: bool,
    pub reason: Option<String>,
}