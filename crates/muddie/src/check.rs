//! `muddie --check`: scripts and plugins read as Muddie reads them,
//! without a window, as a plugin's repository checks them before it is
//! published.

use std::path::{Path, PathBuf};

use crate::plugins::unpack::Files;

/// Checks each path: a plugin's folder, a folder of scripts, or a script.
/// One line said for each mistake; whether there was none.
pub fn run(paths: &[String]) -> bool {
    let Ok(engine) = muddie_script::Engine::new(Default::default()) else {
        eprintln!("muddie: the scripts cannot be started");
        return false;
    };
    let mut wrong = Vec::new();
    let mut checked = 0;
    for path in paths.iter().map(PathBuf::from) {
        checked += 1;
        let ending = path
            .extension()
            .and_then(|ending| ending.to_str())
            .unwrap_or_default();
        if ending == "po"
            || (ending == "toml"
                && path
                    .parent()
                    .and_then(Path::file_name)
                    .is_some_and(|folder| folder == "languages"))
        {
            wrong.extend(language(&path));
        } else if path.join("plugin.toml").is_file() {
            wrong.extend(plugin(&engine, &path));
        } else if path.is_dir() {
            crate::profile::walk(&path, &mut |file| {
                if file.extension().is_some_and(|ending| ending == "luau") {
                    wrong.extend(script(&engine, file));
                }
            });
        } else {
            wrong.extend(script(&engine, &path));
        }
    }
    for mistake in &wrong {
        println!("{mistake}");
    }
    if wrong.is_empty() {
        println!("ok: {checked} checked");
    }
    wrong.is_empty()
}

/// What is wrong with a translation, a `.po`, or a language's words, a
/// `.toml` in a folder `languages`: named by its language, as `es.po`.
fn language(path: &Path) -> Vec<String> {
    let shown = path.display();
    let code = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return vec![format!("{shown}: {error}")],
    };
    match path.extension().is_some_and(|ending| ending == "po") {
        true => (crate::i18n::check_po(&text, code).into_iter())
            .map(|why| format!("{shown}: {why}"))
            .collect(),
        false => (crate::languages::check(code, &text).err().into_iter())
            .map(|why| format!("{shown}: {why}"))
            .collect(),
    }
}

/// What is wrong with a script, as `path:line: why`.
fn script(engine: &muddie_script::Engine, path: &Path) -> Option<String> {
    let shown = path.display();
    let code = match std::fs::read_to_string(path) {
        Ok(code) => code,
        Err(error) => return Some(format!("{shown}: {error}")),
    };
    let (line, why) = engine.check(&code)?;
    Some(format!("{shown}:{line}: {why}"))
}

/// What is wrong with a plugin: as Muddie judges one before keeping it,
/// and each of its scripts and modules.
fn plugin(engine: &muddie_script::Engine, folder: &Path) -> Vec<String> {
    let shown = folder.display();
    let Some(files) = files_of(folder) else {
        return vec![format!("{shown}: its files cannot all be read")];
    };
    let mut wrong = Vec::new();
    match crate::plugins::judge(&files) {
        crate::plugins::Verdict::Ready => {}
        crate::plugins::Verdict::Newer(asked) => wrong.push(format!(
            "{shown}: it asks for Muddie {asked}, newer than this one, {}",
            crate::plugins::version::CURRENT
        )),
        crate::plugins::Verdict::Refused(why) => wrong.push(format!("{shown}: {why}")),
    }
    wrong.extend(scripts_of(&files).filter_map(|name| script(engine, &folder.join(name))));
    wrong
}

/// A plugin's files as Muddie takes them: those at the top, and its
/// modules in lib, as `lib/name`; other folders, as a repository's .git,
/// are not of it.
fn files_of(folder: &Path) -> Option<Files> {
    let mut files = Files::new();
    let plain = |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        let (name, path) = (entry.file_name().into_string().ok()?, entry.path());
        if plain(&path) {
            files.insert(name, std::fs::read(&path).ok()?);
        } else if name == "lib" && path.is_dir() {
            for module in std::fs::read_dir(&path).ok()?.flatten() {
                let (inner, module) = (module.file_name().into_string().ok()?, module.path());
                if plain(&module) && inner.ends_with(".luau") {
                    files.insert(format!("lib/{inner}"), std::fs::read(&module).ok()?);
                }
            }
        }
    }
    Some(files)
}

/// The scripts and modules among a plugin's files.
fn scripts_of(files: &Files) -> impl Iterator<Item = &String> {
    files.keys().filter(|name| name.ends_with(".luau"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin with a mistake in a module, and one that says no api, are
    /// told; a sound one is not.
    #[test]
    fn plugins_and_scripts_are_checked_as_muddie_reads_them() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/check-tests");
        let _ = std::fs::remove_dir_all(&dir);
        let good = dir.join("Good");
        std::fs::create_dir_all(good.join("lib")).unwrap();
        std::fs::write(good.join("plugin.toml"), "name = \"Good\"\napi = 1\n").unwrap();
        std::fs::write(good.join("main.luau"), "echo(require('m').v)").unwrap();
        std::fs::write(good.join("lib/m.luau"), "return {v = 1}").unwrap();
        assert!(run(&[good.display().to_string()]));
        std::fs::write(good.join("lib/m.luau"), "return {v = ").unwrap();
        assert!(!run(&[good.display().to_string()]));
        let old = dir.join("Old");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("plugin.toml"), "name = \"Old\"\n").unwrap();
        std::fs::write(old.join("main.luau"), "echo(1)").unwrap();
        assert!(!run(&[old.display().to_string()]));
        // Kept in its own repository, with .git beside it.
        std::fs::create_dir_all(good.join(".git/objects")).unwrap();
        std::fs::write(good.join("lib/m.luau"), "return {v = 1}").unwrap();
        assert!(run(&[good.display().to_string()]));
        // Translations and languages' words.
        assert!(run(&["po/es.po".to_owned()]), "Muddie's own Spanish");
        std::fs::write(
            dir.join("xx.po"),
            "msgid \"\"\nmsgstr \"X-Language-Name: Xx\\n\"\n\nmsgid \"Hi {0}\"\nmsgstr \"Hola\"\n",
        )
        .unwrap();
        assert!(!run(&[dir.join("xx.po").display().to_string()]));
        std::fs::create_dir_all(dir.join("languages")).unwrap();
        std::fs::write(
            dir.join("languages/xx.toml"),
            "name = \"Xx\"\n[directions]\nnowhere = [\"x\"]\n",
        )
        .unwrap();
        assert!(!run(&[dir.join("languages/xx.toml").display().to_string()]));
        let loose = dir.join("loose.luau");
        std::fs::write(&loose, "echo(1)").unwrap();
        assert!(run(&[loose.display().to_string()]));
        assert!(
            !script(
                &muddie_script::Engine::new(Default::default()).unwrap(),
                &dir.join("none.luau")
            )
            .is_none()
        );
    }
}
