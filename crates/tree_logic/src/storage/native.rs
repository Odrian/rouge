//! JSON files in `saved_trees` beside the running executable, independent of the working directory.
//! Files contain the tree's current HP, counters and child order, not a running `World`.
//! Loading deserializes the data without validating tree topology; use trusted tree files.

use crate::CreatureTree;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Returns `<executable directory>/saved_trees` without creating it.
pub fn saved_trees_dir() -> io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    let directory = executable
        .parent()
        .ok_or_else(|| io::Error::other("executable has no parent directory"))?;
    Ok(directory.join("saved_trees"))
}

/// Saves to `<name>.json`, creating `saved_trees` if needed and overwriting an existing file.
/// `name` must match `tree.name` and be a nonempty file stem, not a path.
/// The `.json` extension is added automatically.
pub fn save_tree(name: &str, tree: &CreatureTree) -> io::Result<()> {
    let directory = saved_trees_dir()?;
    let path = tree_path(&directory, name)?;
    if tree.name != name {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "tree name does not match file name",
        ));
    }
    // Serialize before touching the destination so a serialization error cannot truncate it.
    let json = serde_json::to_vec_pretty(tree).map_err(io::Error::other)?;
    fs::create_dir_all(directory)?;
    fs::write(path, json)
}

/// Loads `<name>.json`. Missing files are reported as `NotFound`; malformed JSON as `InvalidData`.
/// `name` has the same rules as in `save_tree`. Missing or mismatched names in JSON
/// are reported as `InvalidData`; legacy files without `name` are not supported.
pub fn load_tree(name: &str) -> io::Result<CreatureTree> {
    let path = tree_path(&saved_trees_dir()?, name)?;
    let json = fs::read(path)?;
    let tree: CreatureTree = serde_json::from_slice(&json)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if tree.name != name {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "tree name does not match file name",
        ));
    }
    Ok(tree)
}

/// Deletes `<name>.json` without parsing it, including malformed saves.
/// Names follow the same rules as `save_tree`; missing files return `NotFound`.
pub fn delete_tree(name: &str) -> io::Result<()> {
    fs::remove_file(tree_path(&saved_trees_dir()?, name)?)
}

/// Lists UTF-8 file stems of regular `.json` files, sorted by name.
/// A missing directory is an empty list. Files are not parsed here, so the UI
/// can display individual load errors instead of hiding invalid saves.
pub fn list_trees() -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(saved_trees_dir()?) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == "json")
            && let Some(name) = path.file_stem().and_then(|name| name.to_str())
        {
            names.push(name.to_owned());
        }
    }
    names.sort_unstable();
    Ok(names)
}

fn tree_path(directory: &Path, name: &str) -> io::Result<PathBuf> {
    if name.trim().is_empty() || matches!(name, "." | "..") || name.contains(['/', '\\', ':', '\0'])
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "tree name must be a nonempty file stem, not a path",
        ));
    }
    Ok(directory.join(format!("{name}.json")))
}
