use std::collections::BTreeMap;

/// All metadata extracted from a single IFC file.
#[derive(Debug, Clone, Default)]
pub struct IfcFileInfo {
    pub file_name: String,
    pub file_path: String,
    pub relative_path: String,
    /// Schema name, e.g. "IFC4", "IFC2X3", "IFC4X3_ADD2"
    pub ifc_version: String,
    /// From IFCAPPLICATION.ApplicationFullName
    pub application_full_name: String,
    /// From IFCORGANIZATION.Name (via IFCAPPLICATION.ApplicationDeveloper)
    pub application_developer: String,
    /// From IFCAPPLICATION.Version
    pub application_version: String,
    /// From IFCAPPLICATION.ApplicationIdentifier
    pub application_identifier: String,
    /// From FILE_DESCRIPTION – the Model View Definition (MVD) string
    pub view_definition: String,
    /// From FILE_NAME 6th parameter – the originating system / exporter
    pub originating_system: String,
    /// True if IFCMAPCONVERSION or IFCPROJECTEDCRS found in DATA section
    pub has_georeference: bool,
    pub error: Option<String>,
}

/// Aggregate statistics derived from a collection of IFC files.
#[derive(Debug, Clone, Default)]
pub struct AppStats {
    pub total: usize,
    pub with_georeference: usize,
    pub error_count: usize,
    /// Version → count
    pub version_counts: BTreeMap<String, usize>,
    /// Application full name → count
    pub app_counts: BTreeMap<String, usize>,
}

impl AppStats {
    pub fn from_files(files: &[IfcFileInfo]) -> Self {
        let mut stats = AppStats::default();
        stats.total = files.len();
        for f in files {
            if f.has_georeference {
                stats.with_georeference += 1;
            }
            if f.error.is_some() {
                stats.error_count += 1;
            }
            if !f.ifc_version.is_empty() {
                *stats.version_counts.entry(f.ifc_version.clone()).or_insert(0) += 1;
            }
            let app_name = if f.application_full_name.is_empty() {
                "Unknown".to_string()
            } else {
                f.application_full_name.clone()
            };
            *stats.app_counts.entry(app_name).or_insert(0) += 1;
        }
        stats
    }
}
