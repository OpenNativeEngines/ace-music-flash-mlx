use super::*;
use std::io::Write;
use std::os::unix::fs::symlink;

/// Simulate the filesystem rejecting the requested publication operation.
fn unsupported(directory: &Path, kind: ErrorKind) -> PersistError {
    let mut file = NamedTempFile::new_in(directory).unwrap();
    file.write_all(b"complete WAV").unwrap();
    PersistError {
        file,
        error: kind.into(),
    }
}

#[test]
fn a_volume_without_exclusive_rename_or_links_can_publish_the_whole_file() {
    for kind in [
        ErrorKind::Unsupported,
        ErrorKind::PermissionDenied,
        ErrorKind::InvalidInput,
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("song.wav");
        let error = unsupported(dir.path(), kind);
        copy_if_unsupported(&path, error).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"complete WAV");
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
        let control = File::create(dir.path().join("control")).unwrap();
        assert_eq!(
            path.metadata().unwrap().mode(),
            control.metadata().unwrap().mode()
        );
    }
}

#[test]
fn late_files_and_dangling_links_block_the_copy() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("song.wav");
    let link = dir.path().join("link.wav");
    let absent = dir.path().join("absent");
    let error = unsupported(dir.path(), ErrorKind::Unsupported);
    fs::write(&file, b"keep me").unwrap();
    assert_eq!(
        copy_if_unsupported(&file, error).unwrap_err().kind(),
        ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read(&file).unwrap(), b"keep me");
    let error = unsupported(dir.path(), ErrorKind::Unsupported);
    symlink(&absent, &link).unwrap();
    assert!(copy_if_unsupported(&link, error).is_err());
    assert_eq!(link.read_link().unwrap(), absent);
    assert!(!absent.exists());
    let error = unsupported(dir.path(), ErrorKind::AlreadyExists);
    assert_eq!(
        copy_if_unsupported(&absent, error).unwrap_err().kind(),
        ErrorKind::AlreadyExists
    );
    assert!(!absent.exists());
}

#[test]
fn a_failed_copy_removes_only_its_own_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.wav");
    let result = write_new(&path, |out| {
        out.write_all(b"partial")?;
        Err(io::Error::other("write failed"))
    });
    assert!(result.is_err());
    assert!(!path.exists());
    let result = write_new(&path, |out| {
        out.write_all(b"partial")?;
        fs::rename(&path, dir.path().join("moved"))?;
        fs::write(&path, b"another writer")?;
        Err(io::Error::other("write failed"))
    });
    assert!(result.is_err());
    assert_eq!(fs::read(path).unwrap(), b"another writer");
}
