//! Use only a regular directory under the canonical target for generated SDK previews.
pub fn root() -> std::path::PathBuf {
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target");
    let folder = std::env::var_os("MW_PREVIEW_FIXTURES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| target.join("preview-evidence"));
    assert_eq!(folder.parent(), Some(target.as_path()));
    let metadata = target.symlink_metadata().unwrap();
    assert!(metadata.is_dir() && !metadata.is_symlink());
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        assert_eq!(metadata.file_attributes() & 0x400, 0);
    }
    std::fs::create_dir_all(&folder).unwrap();
    assert_eq!(
        folder.canonicalize().unwrap().parent(),
        Some(target.canonicalize().unwrap().as_path())
    );
    assert!(!folder.symlink_metadata().unwrap().is_symlink());
    folder
}
