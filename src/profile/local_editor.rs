//! Explicit, atomic edits of Paw-owned YAML copies. Never read a subscription
//! record or an arbitrary linked source file through this editor.

use super::{MAX_PROFILE_BYTES, Profile};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

// An editor document may include private values. Do not implement Debug.
pub struct Draft {
    directory: PathBuf,
    path: PathBuf,
    original: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveError {
    Invalid,
    Changed,
    Unavailable,
}

/// Cheap lexical eligibility check for the card action; load and save still
/// verify the actual directories and file types on disk.
pub fn is_imported_copy(directory: &Path, path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    parent.parent() == Some(directory)
        && parent
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("profile-") && name.len() > "profile-".len())
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
}

impl Draft {
    pub fn load(directory: &Path, path: &Path) -> io::Result<Self> {
        let verified = verified_path(directory, path)?;
        let original = read_regular(&verified)?;
        Ok(Self {
            directory: directory.into(),
            path: path.into(),
            original,
        })
    }

    pub fn original(&self) -> &str {
        &self.original
    }

    pub fn validate(text: &str) -> Result<(), SaveError> {
        let profile = Profile::parse(text).map_err(|_| SaveError::Invalid)?;
        if !profile.diagnostics().is_empty() {
            return Err(SaveError::Invalid);
        }
        // Run Paw's strict managed-profile constraints with synthetic values.
        // This never starts the engine, fetches providers, or probes a network.
        profile
            .managed_with_https(
                "127.0.0.1:17891".parse().expect("literal listener"),
                17890,
                "validation-only",
                true,
            )
            .map(|_| ())
            .map_err(|_| SaveError::Invalid)
    }

    pub fn save(&self, updated: &str) -> Result<(), SaveError> {
        Self::validate(updated)?;
        let current = verified_path(&self.directory, &self.path).map_err(|_| SaveError::Changed)?;
        let parent = current.parent().ok_or(SaveError::Changed)?;

        // Serialize cooperating Paw saves. Do not hold the guard while editing.
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        let guard = regular_file(&mut options, &parent.join(".edit-lock"))
            .map_err(|_| SaveError::Unavailable)?;
        guard.try_lock().map_err(|_| SaveError::Unavailable)?;

        let mut staged =
            tempfile::NamedTempFile::new_in(parent).map_err(|_| SaveError::Unavailable)?;
        staged
            .write_all(updated.as_bytes())
            .map_err(|_| SaveError::Unavailable)?;
        staged
            .as_file()
            .sync_all()
            .map_err(|_| SaveError::Unavailable)?;

        // Recheck the exact file and contents immediately before replacing it;
        // an external edit must never be silently overwritten.
        if verified_path(&self.directory, &self.path).ok().as_deref() != Some(current.as_path())
            || read_regular(&current).ok().as_deref() != Some(self.original.as_str())
        {
            return Err(SaveError::Changed);
        }
        staged
            .persist(&current)
            .map_err(|_| SaveError::Unavailable)?;
        Ok(())
    }
}

fn verified_path(directory: &Path, path: &Path) -> io::Result<PathBuf> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "Not a Paw imported YAML copy");
    if !is_imported_copy(directory, path) {
        return Err(invalid());
    }
    let parent = path.parent().ok_or_else(invalid)?;
    if !fs::symlink_metadata(directory)?.is_dir() || !fs::symlink_metadata(parent)?.is_dir() {
        return Err(invalid());
    }
    let root = fs::canonicalize(directory)?;
    let actual_parent = fs::canonicalize(parent)?;
    if actual_parent != root.join(parent.file_name().ok_or_else(invalid)?) {
        return Err(invalid());
    }
    let current = actual_parent.join(path.file_name().ok_or_else(invalid)?);
    if !fs::symlink_metadata(&current)?.is_file() {
        return Err(invalid());
    }
    Ok(current)
}

fn regular_file(options: &mut OpenOptions, path: &Path) -> io::Result<File> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(io::Error::other("Cannot edit a reparse point"));
        }
    }
    if !metadata.is_file() {
        return Err(io::Error::other("Cannot edit a non-regular file"));
    }
    Ok(file)
}

fn read_regular(path: &Path) -> io::Result<String> {
    let mut options = OpenOptions::new();
    let mut source = String::new();
    regular_file(options.read(true), path)?
        .take(MAX_PROFILE_BYTES as u64 + 1)
        .read_to_string(&mut source)?;
    if source.len() > MAX_PROFILE_BYTES {
        return Err(io::Error::other("Profile exceeds the size limit"));
    }
    Ok(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_atomically_saves_only_the_imported_copy() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("imports");
        let source = temp.path().join("Original.yaml");
        fs::write(&source, "mode: direct\n").unwrap();
        assert!(Draft::load(&directory, &source).is_err());
        let staged = super::super::local_import::stage_yaml(&source, &directory).unwrap();
        let path = staged.path().to_path_buf();
        staged.keep();
        let draft = Draft::load(&directory, &path).unwrap();
        assert_eq!(draft.original(), "mode: direct\n");
        assert_eq!(draft.save("not: [valid"), Err(SaveError::Invalid));
        assert_eq!(
            draft.save("listeners: [{port: 9000}]\n"),
            Err(SaveError::Invalid)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "mode: direct\n");
        draft.save("# keep the source text\nmode: rule\n").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# keep the source text\nmode: rule\n"
        );
        assert_eq!(fs::read_to_string(&source).unwrap(), "mode: direct\n");
        assert_eq!(draft.save("mode: global\n"), Err(SaveError::Changed));
    }

    #[cfg(unix)]
    #[test]
    fn refuses_indirect_import_paths_and_preserves_external_edits() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("imports");
        let real = dir.join("profile-fixture");
        fs::create_dir_all(&real).unwrap();
        let original = real.join("Owned.yaml");
        fs::write(&original, "mode: direct\n").unwrap();
        symlink(&real, dir.join("profile-link")).unwrap();
        assert!(Draft::load(&dir, &dir.join("profile-link/Owned.yaml")).is_err());
        symlink(&original, real.join("Link.yaml")).unwrap();
        assert!(Draft::load(&dir, &real.join("Link.yaml")).is_err());
        let draft = Draft::load(&dir, &original).unwrap();
        fs::write(&original, "mode: global\n").unwrap();
        assert_eq!(draft.save("mode: rule\n"), Err(SaveError::Changed));
        assert_eq!(fs::read_to_string(&original).unwrap(), "mode: global\n");
    }
}
