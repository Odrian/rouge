//! Per-origin browser saves. No access to the desktop filesystem.
use crate::CreatureTree;
use std::io;

const PREFIX: &str = "rougebrainia.tree.v1:";

fn js_error(error: impl core::fmt::Debug) -> io::Error {
    io::Error::other(format!("{error:?}"))
}

fn storage() -> io::Result<web_sys::Storage> {
    web_sys::window()
        .ok_or_else(|| io::Error::other("Browser window is unavailable"))?
        .local_storage()
        .map_err(js_error)?
        .ok_or_else(|| io::Error::other("localStorage is unavailable"))
}

fn key(name: &str) -> io::Result<String> {
    if name.trim().is_empty() || matches!(name, "." | "..") || name.contains(['/', '\\', ':', '\0'])
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "tree name must be a nonempty file stem, not a path",
        ));
    }
    Ok(format!("{PREFIX}{name}"))
}

/// Saves JSON atomically under the tree name. Storage/quota errors leave the old value intact.
pub fn save_tree(name: &str, tree: &CreatureTree) -> io::Result<()> {
    let key = key(name)?;
    if tree.name != name {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "tree name does not match save name",
        ));
    }
    let json = serde_json::to_string_pretty(tree).map_err(io::Error::other)?;
    storage()?.set_item(&key, &json).map_err(js_error)
}

/// Reads fresh JSON; malformed data or a mismatched name is `InvalidData`.
pub fn load_tree(name: &str) -> io::Result<CreatureTree> {
    let key = key(name)?;
    let json = storage()?
        .get_item(&key)
        .map_err(js_error)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Saved tree not found"))?;
    let tree: CreatureTree = serde_json::from_str(&json)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if tree.name != name {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "tree name does not match save name",
        ));
    }
    Ok(tree)
}

/// Deletes a save, including malformed JSON, without touching unrelated localStorage keys.
pub fn delete_tree(name: &str) -> io::Result<()> {
    let key = key(name)?;
    let storage = storage()?;
    if storage.get_item(&key).map_err(js_error)?.is_none() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Saved tree not found",
        ));
    }
    storage.remove_item(&key).map_err(js_error)
}

/// Lists only this application's saves, sorted by name; invalid JSON remains visible.
pub fn list_trees() -> io::Result<Vec<String>> {
    let storage = storage()?;
    let mut names = Vec::new();
    for index in 0..storage.length().map_err(js_error)? {
        if let Some(key) = storage.key(index).map_err(js_error)?
            && let Some(name) = key.strip_prefix(PREFIX)
        {
            names.push(name.to_owned());
        }
    }
    names.sort_unstable();
    Ok(names)
}
