use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct App {
    /// `<source>:<key name>`, for example `hklm64:7-Zip`.
    pub id: String,
    pub name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_command: Option<String>,
    pub quiet_uninstall_command: Option<String>,
    pub size_kb: Option<u64>,
    pub is_msi: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Directory,
    RegistryKey,
}

/// Something found on the system that might belong to an app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub kind: TargetKind,
    /// A Windows path, or a registry path such as `HKLM64\Software\Foo`.
    pub path: String,
    pub name: String,
    /// Name of the parent folder/key when it is a publisher container.
    pub publisher_dir: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Blocked,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reason {
    pub weight: i32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Leftover {
    #[serde(flatten)]
    pub candidate: Candidate,
    pub confidence: Confidence,
    pub score: i32,
    pub reasons: Vec<Reason>,
}
