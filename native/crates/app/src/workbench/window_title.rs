//! windowTitle.ts `getWindowTitle` with labels.ts `template`: the window title from `window.title` and
//! `window.titleSeparator` (rscode#1441).

use std::collections::HashMap;
use std::path::Path;

use config::workspace::{Workspace, is_untitled_workspace};

use super::Workbench;
use crate::quick_input::path_label;

/// windowTitle.ts `defaultWindowTitle` and `defaultWindowTitleSeparator` as core-settings.json registers them.
const DEFAULT_TITLE: &str = "${activeEditorShort}${separator}${rootName}${separator}${folderLocation}${separator}${profileName}";
const DEFAULT_SEPARATOR: &str = " \u{2014} ";

/// windowTitle.ts `TITLE_DIRTY`.
const TITLE_DIRTY: &str = "\u{25cf} ";

/// A value of labels.ts `template`: text, or the conditional `${separator}` (`ISeparator`).
pub(super) enum TemplateValue {
    Text(String),
    Separator(String),
}

#[derive(PartialEq)]
enum Segment {
    Text,
    Variable,
    Separator,
}

/// labels.ts `template`: `${name}` replaced by its value, unknown or empty names dropped, and a separator kept only
/// between two non-empty values or texts.
pub(super) fn template(template: &str, values: &HashMap<&str, TemplateValue>) -> String {
    let mut segments: Vec<(Segment, String)> = Vec::new();
    let mut in_variable = false;
    let mut current = String::new();
    for char in template.chars() {
        if char == '$' || (in_variable && char == '{') {
            if !current.is_empty() {
                segments.push((Segment::Text, std::mem::take(&mut current)));
            }
            in_variable = true;
        } else if char == '}' && in_variable {
            match values.get(current.as_str()) {
                Some(TemplateValue::Text(text)) if !text.is_empty() => segments.push((Segment::Variable, text.clone())),
                Some(TemplateValue::Separator(label)) if segments.last().is_none_or(|(segment, _)| *segment != Segment::Separator) => {
                    segments.push((Segment::Separator, label.clone()));
                }
                _ => {}
            }
            current.clear();
            in_variable = false;
        } else {
            current.push(char);
        }
    }
    if !current.is_empty() && !in_variable {
        segments.push((Segment::Text, current));
    }
    let kept = |index: usize| {
        let around = [index.checked_sub(1).and_then(|left| segments.get(left)), segments.get(index + 1)];
        around.iter().all(|segment| segment.is_some_and(|(segment, value)| *segment != Segment::Separator && !value.is_empty()))
    };
    segments.iter().enumerate().filter(|(index, (segment, _))| *segment != Segment::Separator || kept(*index)).map(|(_, (_, value))| value.as_str()).collect()
}

impl Workbench {
    /// windowTitle.ts `getFullWindowTitle`: `getWindowTitle`, or `nameLong` when it is empty, with the title
    /// decorations, other whitespace than spaces made spaces.
    pub(crate) fn window_title(&self) -> String {
        let title = self.setting("window.title");
        let title = template(title.as_str().unwrap_or(DEFAULT_TITLE), &self.window_title_values());
        let title = match title.is_empty() {
            true => crate::product::name_long().to_string(),
            false => title,
        };
        self.title_decorated(title).chars().map(|char| if char.is_whitespace() { ' ' } else { char }).collect()
    }

    /// The variables of `getWindowTitle` the port can supply. `folderLocation`, `remoteName`, `focusedView`,
    /// `activeEditorState` and the variables views register stay empty.
    fn window_title_values(&self) -> HashMap<&'static str, TemplateValue> {
        let workspace = self.workspace();
        let editor = self.title_editor();
        // EditorResourceAccessor `getOriginalUri`: a notebook's tab stands for its file.
        let resource = self.active_notebook_resource().or_else(|| editor.map(|editor| (editor.document().scheme.clone(), editor.document().path.clone())));
        let file = resource.filter(|(scheme, _)| scheme == "file").map(|(_, path)| path);
        let folder = file.as_deref().and_then(Path::parent);
        let active_editor_short = editor.map(|editor| self.editor_name(editor)).unwrap_or_default();
        let active_editor_medium = file.as_deref().map(|file| path_label(file, workspace)).unwrap_or_else(|| active_editor_short.clone());
        let active_editor_long = file.as_deref().map(|file| path_label(file, None)).unwrap_or_else(|| active_editor_medium.clone());
        let root_name = workspace.map(Workspace::label).unwrap_or_default();
        let root_name_short = match workspace.and_then(|workspace| workspace.file.as_deref()) {
            Some(file) if !is_untitled_workspace(file) => file.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            _ => root_name.clone(),
        };
        let root = workspace.and_then(|workspace| workspace.file.clone().or_else(|| workspace.folders.first().map(|folder| folder.fs_path().to_path_buf())));
        // WorkbenchState.FOLDER: the window's one folder; otherwise the folder of the active file.
        let workspace_folder = workspace.and_then(|workspace| match workspace.file {
            None => workspace.folders.first(),
            Some(_) => file.as_deref().and_then(|file| workspace.folder_of(file)),
        });
        let dirty = editor.filter(|editor| self.editor_shows_dirty(editor)).map(|_| TITLE_DIRTY.to_owned()).unwrap_or_default();
        let profile_name = self.user_data_profiles.state.as_ref().filter(|state| !state.current.is_default).map(|state| state.current.name.clone()).unwrap_or_default();
        let separator = self.setting("window.titleSeparator").as_str().unwrap_or(DEFAULT_SEPARATOR).to_owned();
        let text = |value: String| TemplateValue::Text(value);
        HashMap::from([
            ("activeEditorShort", text(active_editor_short)),
            ("activeEditorMedium", text(active_editor_medium)),
            ("activeEditorLong", text(active_editor_long)),
            ("activeEditorLanguageId", text(editor.map(|editor| editor.document().language_id.clone()).unwrap_or_default())),
            ("activeFolderShort", text(folder.and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default())),
            ("activeFolderMedium", text(folder.map(|folder| path_label(folder, workspace)).unwrap_or_default())),
            ("activeFolderLong", text(folder.map(|folder| path_label(folder, None)).unwrap_or_default())),
            ("rootName", text(root_name)),
            ("rootNameShort", text(root_name_short)),
            ("rootPath", text(root.as_deref().map(|root| path_label(root, None)).unwrap_or_default())),
            ("folderName", text(workspace_folder.map(|folder| folder.name.clone()).unwrap_or_default())),
            ("folderPath", text(workspace_folder.map(|folder| path_label(folder.fs_path(), None)).unwrap_or_default())),
            ("dirty", text(dirty)),
            ("appName", text(crate::product::name_long().to_string())),
            ("profileName", text(profile_name)),
            ("separator", TemplateValue::Separator(separator)),
        ])
    }
}

#[cfg(test)]
mod tests;
