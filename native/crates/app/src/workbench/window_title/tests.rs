use std::collections::HashMap;
use std::path::Path;

use exthost::scan::scan_extension;
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::json;

use super::{TemplateValue, template};
use crate::host_sync::HostSync;
use crate::languages::Languages;
use crate::theme::load_theme;
use crate::workbench::Workbench;

fn apply(text: &str, pairs: &[(&'static str, &str)], separator: Option<&str>) -> String {
    let mut values: HashMap<&str, TemplateValue> = pairs.iter().map(|(name, value)| (*name, TemplateValue::Text(value.to_string()))).collect();
    if let Some(separator) = separator {
        values.insert("separator", TemplateValue::Separator(separator.to_owned()));
    }
    template(text, &values)
}

// labels.test.ts `template`.
#[test]
fn template_fills_variables_and_keeps_a_separator_only_between_values() {
    assert_eq!(apply("Foo Bar", &[], None), "Foo Bar");
    assert_eq!(apply("Foo${}Bar", &[], None), "FooBar");
    assert_eq!(apply("$FooBar", &[], None), "");
    assert_eq!(apply("}FooBar", &[], None), "}FooBar");
    assert_eq!(apply("Foo ${one} Bar", &[("one", "value")], None), "Foo value Bar");
    assert_eq!(apply("Foo ${one} Bar ${two}", &[("one", "value"), ("two", "other value")], None), "Foo value Bar other value");

    assert_eq!(apply("Foo${separator}Bar", &[], None), "FooBar");
    assert_eq!(apply("Foo${separator}Bar", &[], Some(" - ")), "Foo - Bar");
    assert_eq!(apply("${separator}Foo${separator}Bar", &[("value", "something")], Some(" - ")), "Foo - Bar");
    assert_eq!(apply("${value} Foo${separator}Bar", &[("value", "something")], Some(" - ")), "something Foo - Bar");

    let mac = "${activeEditorShort}${separator}${rootName}";
    assert_eq!(apply(mac, &[("activeEditorShort", ""), ("rootName", "")], Some(" - ")), "");
    assert_eq!(apply(mac, &[("activeEditorShort", ""), ("rootName", "root")], Some(" - ")), "root");
    assert_eq!(apply(mac, &[("activeEditorShort", "markdown.txt"), ("rootName", "root")], Some(" - ")), "markdown.txt - root");

    let other = "${dirty}${activeEditorShort}${separator}${rootName}${separator}${appName}";
    let app = "Visual Studio Code";
    assert_eq!(apply(other, &[("dirty", ""), ("activeEditorShort", ""), ("rootName", ""), ("appName", "")], Some(" - ")), "");
    assert_eq!(apply(other, &[("dirty", ""), ("activeEditorShort", ""), ("rootName", ""), ("appName", app)], Some(" - ")), app);
    assert_eq!(apply(other, &[("dirty", ""), ("activeEditorShort", "Untitled-1"), ("rootName", ""), ("appName", app)], Some(" - ")), "Untitled-1 - Visual Studio Code");
    assert_eq!(apply(other, &[("dirty", ""), ("activeEditorShort", ""), ("rootName", "monaco"), ("appName", app)], Some(" - ")), "monaco - Visual Studio Code");
    assert_eq!(apply(other, &[("dirty", ""), ("activeEditorShort", "somefile.txt"), ("rootName", "monaco"), ("appName", app)], Some(" - ")), "somefile.txt - monaco - Visual Studio Code");
    assert_eq!(apply(other, &[("dirty", "* "), ("activeEditorShort", "somefile.txt"), ("rootName", "monaco"), ("appName", app)], Some(" - ")), "* somefile.txt - monaco - Visual Studio Code");

    let short = "${dirty}${activeEditorShort}${separator}${rootNameShort}${separator}${appName}";
    let values = [("dirty", ""), ("activeEditorShort", ""), ("rootName", "monaco (Workspace)"), ("rootNameShort", "monaco"), ("appName", app)];
    assert_eq!(apply(short, &values, Some(" - ")), "monaco - Visual Studio Code");
}

fn workbench<'a>(file: &Path, cx: &'a mut TestAppContext) -> (Entity<Workbench>, &'a mut VisualTestContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = load_theme(&[themes], "Dark Modern").unwrap();
    // A fresh writable User folder, so the test can write the settings.
    let user = std::env::temp_dir().join(format!("code-gpui-window-title-user-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&user);
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(user.join("settings.json"), "{}").unwrap();
    let settings = std::sync::Arc::new(std::sync::Mutex::new(config::service::Settings::load(config::registry::Registry::with_extensions(&[]), user, None)));
    cx.add_window_view(|window, cx| {
        let mut workbench = Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), settings, HostSync::new(std::sync::mpsc::channel().0), cx);
        workbench.open_file(file.to_path_buf(), true, window, cx);
        workbench
    })
}

fn set(workbench: &Entity<Workbench>, cx: &mut VisualTestContext, key: &str, value: serde_json::Value) {
    workbench.update(cx, |workbench, _| {
        workbench.settings.lock().unwrap().update_value(key, Some(&value), config::service::Target::User, None, &[]).unwrap();
    });
}

#[gpui::test]
fn the_window_title_follows_window_title_and_its_separator(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("code-gpui-window-title-{}.txt", std::process::id()));
    std::fs::write(&file, "a").unwrap();
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    let (workbench, cx) = workbench(&file, cx);
    let title = |cx: &mut VisualTestContext| workbench.read_with(cx, |workbench, _| workbench.window_title());

    assert_eq!(title(cx), name, "the registered default: the file, no folder");

    // The title is read on every render, so a changed setting shows without reopening the window.
    set(&workbench, cx, "window.title", json!("MyTitle"));
    assert_eq!(title(cx), "MyTitle");

    set(&workbench, cx, "window.title", json!("${dirty}${activeEditorShort}${separator}${appName}"));
    set(&workbench, cx, "window.titleSeparator", json!(" | "));
    assert_eq!(title(cx), format!("{name} | RSCode"));
    std::fs::remove_file(&file).unwrap();
}
