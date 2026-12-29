//! The options of an import as a value of their own: kept from one import to the next, and saved under names.

use serde::{Deserialize, Serialize};

use super::super::{ImportDialog, controls};
use crate::LightcraftApp;
use crate::i18n::tr;

/// How many folders "Recent" remembers.
const RECENT: usize = 6;

/// Everything an import can be asked for apart from which photos: what a saved set of options holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ImportSettings {
    pub copy: bool,
    pub move_files: bool,
    pub dng: bool,
    pub destination: String,
    pub subfolder: String,
    pub organize: String,
    pub missing_date: lightcraft_engine::import::MissingDate,
    pub folder_template: String,
    pub rename: String,
    pub rename_start: usize,
    pub backup: String,
    pub import_duplicates: bool,
    pub build_previews: String,
    pub smart_previews: bool,
    pub eject: bool,
    pub subfolders: Option<bool>,
    pub preset: String,
    pub metadata_preset: String,
    pub keywords: String,
    pub recipe: std::collections::BTreeMap<String, f64>,
}

impl ImportSettings {
    pub fn of(d: &ImportDialog) -> Self {
        ImportSettings {
            copy: d.copy,
            move_files: d.move_files,
            dng: d.dng,
            destination: d.destination.clone(),
            subfolder: d.subfolder.clone(),
            organize: d.organize.clone(),
            missing_date: d.missing_date,
            folder_template: d.folder_template.clone(),
            rename: d.rename.clone(),
            rename_start: d.rename_start,
            backup: d.backup.clone(),
            import_duplicates: d.import_duplicates,
            build_previews: d.build_previews.clone(),
            smart_previews: d.smart_previews,
            eject: d.eject,
            subfolders: d.subfolders,
            preset: d.preset.clone(),
            metadata_preset: d.metadata_preset.clone(),
            keywords: d.keywords.clone(),
            recipe: d.recipe.clone(),
        }
    }

    /// Set `d` as these options say; the photos it lists keep their check marks where the options let them.
    pub fn apply(&self, d: &mut ImportDialog) {
        d.set_transfer(self.copy, self.move_files);
        d.set_import_duplicates(self.import_duplicates);
        let s = self.clone();
        d.dng = s.dng;
        d.destination = s.destination;
        d.subfolder = s.subfolder;
        d.organize = s.organize;
        d.missing_date = s.missing_date;
        d.folder_template = s.folder_template;
        d.rename = s.rename;
        d.rename_start = s.rename_start;
        d.backup = s.backup;
        d.build_previews = s.build_previews;
        d.smart_previews = s.smart_previews;
        d.eject = s.eject;
        d.subfolders = s.subfolders;
        d.preset = s.preset;
        d.metadata_preset = s.metadata_preset;
        d.keywords = s.keywords;
        d.recipe = s.recipe;
    }
}

/// An import was started from the full-window screen: the next one starts with its options, less what describes these
/// photos alone (the keywords and the subfolder), and its folders lead the recent ones.
pub(in super::super) fn remember(app: &mut LightcraftApp, d: &ImportDialog) {
    let mut kept = ImportSettings { keywords: String::new(), subfolder: String::new(), ..ImportSettings::of(d) };
    if d.staged {
        // a camera's staged photos are moved without anyone choosing it, out of a folder that is temporary: neither is
        // for the next import
        (kept.copy, kept.move_files) = app.ui.import_last.as_ref().map_or((true, false), |last| (last.copy, last.move_files));
        app.ui.import_last = Some(kept);
        return;
    }
    app.ui.import_last = Some(kept);
    for source in d.sources.iter().rev().filter(|s| !d.candidates.iter().any(|c| c.path == **s)) {
        app.ui.import_recent.retain(|r| r != source);
        app.ui.import_recent.insert(0, source.clone());
    }
    app.ui.import_recent.truncate(RECENT);
}

/// The bottom bar's saved sets: choose one, save the options as one, delete the chosen one. Laid out right to left.
pub(super) fn preset_controls(app: &mut LightcraftApp, ui: &mut egui::Ui, d: &mut ImportDialog) {
    let naming_id = egui::Id::unique("import-preset-naming");
    let now = ImportSettings::of(d);
    let chosen = app.ui.import_presets.iter().find(|(_, s)| **s == now).map(|(name, _)| name.clone());
    if let Some(mut name) = ui.ctx().data(|m| m.get_temp::<String>(naming_id)) {
        let cancel = controls::button(ui, "importPresetCancel", "Cancel", false).clicked();
        let can = !name.trim().is_empty();
        let save = ui.add_enabled_ui(can, |ui| controls::button(ui, "importPresetSave", "Save", false)).inner.clicked();
        controls::text(ui, "field:importPresetName", "Import preset name", &mut name, "Name of these options", 180.0);
        if save && can {
            app.ui.import_presets.insert(name.trim().to_owned(), now);
        }
        ui.ctx().data_mut(|m| {
            if save || cancel {
                m.remove::<String>(naming_id);
            } else {
                m.insert_temp(naming_id, name);
            }
        });
        return;
    }
    if controls::button(ui, "importPresetNew", "Save Options…", false).on_hover_text(tr("Save these import options under a name")).clicked() {
        ui.ctx().data_mut(|m| m.insert_temp(naming_id, chosen.clone().unwrap_or_default()));
    }
    if let Some(name) = &chosen
        && controls::button(ui, "importPresetDelete", "Delete", false).on_hover_text(tr("Delete the chosen import preset")).clicked()
    {
        app.ui.import_presets.remove(name);
    }
    if app.ui.import_presets.is_empty() {
        return;
    }
    let mut options = vec![("", tr("Custom"))];
    options.extend(app.ui.import_presets.keys().map(|k| (k.as_str(), k.as_str())));
    let picked = controls::select(ui, "importPreset", "Import preset", chosen.as_deref().unwrap_or(""), &options, false);
    ui.label(egui::RichText::new(tr("Import preset")).color(crate::theme::Tokens::get(ui.ctx()).text_dim));
    if let Some(preset) = picked.and_then(|name| app.ui.import_presets.get(&name).cloned()) {
        preset.apply(d);
    }
}
