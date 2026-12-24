//! Small files use Git blob IDs. LFS objects use the SHA-256 of their contents.

mod catalog;

use super::error::{Code, Failure, Result};
use catalog::{EIGHT_BIT, FOUR_BIT, LANGUAGE, SHARED};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const HINT: &str = "Point --model at a complete local copy of the revision listed by describe.";

pub(super) struct Checkpoint<'a> {
    pub root: &'a Path,
    pub language: PathBuf,
    pub bits: i32,
}

impl<'a> Checkpoint<'a> {
    pub fn verify(path: &'a str) -> Result<Self> {
        let root = Path::new(path);
        if !root
            .metadata()
            .map_err(file_error("Model directory"))?
            .is_dir()
        {
            return Err(Code::ModelInvalid.error("--model", "Expected a model directory.", HINT));
        }
        let exists = |name| root.join(name).try_exists().map_err(file_error(name));
        let four = exists("lm-mlx-4bit")?;
        let eight = exists("lm-mlx-8bit")?;
        let bits = match (four, eight) {
            (true, false) => 4,
            (false, true) => 8,
            (false, false) => {
                return Err(Code::ModelMissing.error(
                    "--model",
                    "No MLX language model found.",
                    HINT,
                ))
            }
            (true, true) => {
                return Err(Code::ModelInvalid.error(
                    "--model",
                    "Ambiguous MLX language model.",
                    "Select a directory with one language model.",
                ))
            }
        };
        let language = root.join(format!("lm-mlx-{bits}bit"));
        let variant = if bits == 4 { FOUR_BIT } else { EIGHT_BIT };
        let files = variant
            .iter()
            .chain(LANGUAGE)
            .map(|file| (file, language.as_path()))
            .chain(SHARED.iter().map(|file| (file, root)));
        // Check the whole layout before streaming any multi-gigabyte weights.
        for (file, directory) in files.clone() {
            file.check_size(directory)?;
        }
        for (file, directory) in files {
            file.verify(directory)?;
        }
        Ok(Self {
            root,
            language,
            bits,
        })
    }
}

fn file_error(name: &str) -> impl Fn(io::Error) -> Failure + '_ {
    move |error| {
        let code = match error.kind() {
            io::ErrorKind::NotFound => Code::ModelMissing,
            _ => Code::ModelInvalid,
        };
        code.error("--model", format!("{name}: {error}"), HINT)
    }
}

struct File(&'static str, u64, &'static str);

impl File {
    fn check_size(&self, directory: &Path) -> Result<()> {
        let Self(name, size, _) = *self;
        let metadata = directory.join(name).metadata().map_err(file_error(name))?;
        if !metadata.is_file() || metadata.len() != size {
            return Err(Code::ModelInvalid.error(
                "--model",
                format!("Invalid file or size for {name}."),
                HINT,
            ));
        }
        Ok(())
    }

    fn verify(&self, directory: &Path) -> Result<()> {
        let Self(name, size, expected) = *self;
        let mut input = fs::File::open(directory.join(name)).map_err(file_error(name))?;
        let digest = if expected.len() == 40 {
            let mut blob = Sha1::new();
            blob.update(format!("blob {size}\0"));
            io::copy(&mut input, &mut blob).map_err(file_error(name))?;
            format!("{:x}", blob.finalize())
        } else {
            let mut contents = Sha256::new();
            io::copy(&mut input, &mut contents).map_err(file_error(name))?;
            format!("{:x}", contents.finalize())
        };
        if digest != expected {
            return Err(Code::ModelInvalid.error(
                "--model",
                format!("{name} differs from the supported revision."),
                HINT,
            ));
        }
        Ok(())
    }
}

#[test]
fn both_kinds_of_catalog_id_reject_a_same_size_substitution() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample");
    for digest in [
        "f2ba8f84ab5c1bce84a7b441cb1959cfc7093b7f",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    ] {
        let file = File("sample", 3, digest);
        fs::write(&path, "abc").unwrap();
        file.check_size(dir.path()).unwrap();
        file.verify(dir.path()).unwrap();
        fs::write(&path, "bad").unwrap();
        assert!(matches!(
            file.verify(dir.path()).unwrap_err().code,
            Code::ModelInvalid
        ));
    }
}
