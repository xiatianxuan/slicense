use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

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
    Cc0,
    Bsl1,
    ZeroBsd,
    CcBy4,
    Epl2,
    Osl3,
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
            "CC0-1.0" | "CC0" => LicenseType::Cc0,
            "0BSD" => LicenseType::ZeroBsd,
            "BSL-1.0" | "BOOST" | "BOOST SOFTWARE LICENSE" => LicenseType::Bsl1,
            "CC-BY-4.0" | "CCBY4" | "CREATIVE COMMONS ATTRIBUTION 4.0" => LicenseType::CcBy4,
            "EPL-2.0" | "EPL2" | "ECLIPSE PUBLIC LICENSE 2.0" => LicenseType::Epl2,
            "OSL-3.0" | "OSL3" | "OPEN SOFTWARE LICENSE 3.0" => LicenseType::Osl3,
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
            LicenseType::Cc0 => write!(f, "CC0-1.0"),
            LicenseType::Bsl1 => write!(f, "BSL-1.0"),
            LicenseType::ZeroBsd => write!(f, "0BSD"),
            LicenseType::CcBy4 => write!(f, "CC-BY-4.0"),
            LicenseType::Epl2 => write!(f, "EPL-2.0"),
            LicenseType::Osl3 => write!(f, "OSL-3.0"),
            LicenseType::Custom(s) => write!(f, "{}", s),
        }
    }
}

impl FromStr for LicenseType {
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(LicenseType::from_str(s))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct License {
    pub license_type: LicenseType,
    pub name: String,
    pub template: String,
    pub url: String,
}

impl License {
    pub fn get_template(&self) -> &str {
        &self.template
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenseCompatibility {
    pub license1: LicenseType,
    pub license2: LicenseType,
    pub compatible: bool,
    pub reason: Option<String>,
}