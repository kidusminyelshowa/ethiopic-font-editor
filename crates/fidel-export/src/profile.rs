//! Run a saved export profile: every chosen format and instance into one
//! folder, with the profile's filters applied on the way out.

use std::path::{Path, PathBuf};

use fidel_core::{ExportFormat, ExportProfile, Project};

use crate::{ExportError, ExportOptions};

/// What one profile run wrote.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRun {
    pub files: Vec<String>,
    /// Problems that did not stop the other files.
    pub problems: Vec<String>,
}

/// The project with the profile's subset applied: characters the chosen
/// languages do not use are excluded. Characters outside the Ethiopic table
/// (the space, Latin) stay.
pub fn filtered(project: &Project, profile: &ExportProfile) -> Project {
    let mut p = project.clone();
    if !profile.languages.is_empty() {
        for e in fidel_core::charset::entries() {
            let ethiopic = !e.set.is_latin();
            if ethiopic && !profile.languages.iter().any(|l| l.contains(e.cp)) {
                p.info.excluded.insert(e.cp);
            }
        }
    }
    p
}

fn file_stem(family: &str, style: &str) -> String {
    format!("{family}-{style}").replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "")
}

fn write(path: &Path, bytes: &[u8], files: &mut Vec<String>) -> Result<(), ExportError> {
    std::fs::write(path, bytes).map_err(|e| ExportError::Write(format!("{}: {e}", path.display())))?;
    files.push(path.display().to_string());
    Ok(())
}

/// Write the profile's files into `dir`.
pub fn run(project: &Project, profile: &ExportProfile, options: &ExportOptions, dir: &Path) -> ProfileRun {
    let p = filtered(project, profile);
    let mut files = Vec::new();
    let mut problems = Vec::new();
    let family = options.family_name.trim().to_string();
    let mut statics = options.clone();
    statics.remove_overlap = profile.remove_overlap;
    let wants = |f: ExportFormat| profile.formats.contains(&f);

    if wants(ExportFormat::Ttf) || wants(ExportFormat::Woff) {
        // (style, bytes) for each static font.
        let mut fonts: Vec<(String, Result<Vec<u8>, ExportError>)> = Vec::new();
        let instances: Vec<_> = p.design.instances.iter().filter(|i| i.export).collect();
        if profile.instances && !instances.is_empty() {
            for inst in instances {
                fonts.push((inst.name.clone(), crate::export_instance(&p, inst, &statics).map(|f| f.bytes)));
            }
        } else {
            let style = if statics.style_name.trim().is_empty() {
                "Regular".into()
            } else {
                statics.style_name.clone()
            };
            fonts.push((style, crate::export(&p.default_project(), &statics).map(|f| f.bytes)));
        }
        for (style, bytes) in fonts {
            let stem = file_stem(&family, &style);
            let result = bytes.and_then(|b| {
                if wants(ExportFormat::Ttf) {
                    write(&dir.join(format!("{stem}.ttf")), &b, &mut files)?;
                }
                if wants(ExportFormat::Woff) {
                    let w = crate::woff::to_woff(&b).map_err(ExportError::Write)?;
                    write(&dir.join(format!("{stem}.woff")), &w, &mut files)?;
                }
                Ok(())
            });
            if let Err(e) = result {
                problems.push(format!("{style}: {e}"));
            }
        }
    }

    if wants(ExportFormat::Variable) || wants(ExportFormat::VariableWoff) {
        let stem = format!("{}-VF", file_stem(&family, "").trim_end_matches('-'));
        let result = crate::export_variable(&p, options).and_then(|vf| {
            if wants(ExportFormat::Variable) {
                write(&dir.join(format!("{stem}.ttf")), &vf.bytes, &mut files)?;
            }
            if wants(ExportFormat::VariableWoff) {
                let w = crate::woff::to_woff(&vf.bytes).map_err(ExportError::Write)?;
                write(&dir.join(format!("{stem}.woff")), &w, &mut files)?;
            }
            Ok(())
        });
        if let Err(e) = result {
            problems.push(format!("Variable: {e}"));
        }
    }

    if wants(ExportFormat::Ufo) {
        let stem = file_stem(&family, "").trim_end_matches('-').to_string();
        match crate::ufo::write_designspace(&p, &dir.join(format!("{stem}.designspace")), &family) {
            Ok(mut f) => files.append(&mut f),
            Err(e) => problems.push(format!("UFO: {e}")),
        }
    }
    ProfileRun { files, problems }
}

/// Where a profile writes when its folder is set.
pub fn folder(profile: &ExportProfile) -> Option<PathBuf> {
    let f = profile.folder.trim();
    (!f.is_empty()).then(|| PathBuf::from(f))
}
