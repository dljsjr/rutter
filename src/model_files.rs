use sha2::{Digest, Sha256};
use std::cell::OnceCell;
use std::env;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::http::StatusCode;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

#[cfg(test)]
mod tests;

const OFFLINE_HELP: &str =
    "set RUTTER_BLINK_MODEL_DIR to a complete local copy of the pinned Blink-8M revision";

#[derive(Debug, thiserror::Error)]
pub enum ModelFilesError {
    #[error("cannot download Blink model file {name} from Hugging Face: {source}; {OFFLINE_HELP}")]
    Download {
        name: &'static str,
        #[source]
        source: ureq::Error,
    },
    #[error("cannot read download for Blink model file {name}: {source}; {OFFLINE_HELP}")]
    DownloadBody {
        name: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("Blink model file {path} has the wrong SHA-256 checksum; {OFFLINE_HELP}")]
    Checksum { path: PathBuf },
    #[error(
        "Blink model file {path} does not have the expected size ({expected} bytes); {OFFLINE_HELP}"
    )]
    Size { path: PathBuf, expected: u64 },
    #[error("cannot find the user cache directory; {OFFLINE_HELP}")]
    NoCacheDirectory,
    #[error("Blink model path {path} is not a file; {OFFLINE_HELP}")]
    NotAFile { path: PathBuf },
    #[error("cannot read Blink model file {path}: {source}; {OFFLINE_HELP}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot lock Blink model cache at {path}: {source}; {OFFLINE_HELP}")]
    Lock {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot write Blink model cache at {path}: {source}; {OFFLINE_HELP}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

struct ModelFile {
    name: &'static str,
    size: u64,
    checksum: &'static str,
}

impl ModelFile {
    fn check_size(&self, path: &Path, size: u64) -> Result<(), ModelFilesError> {
        if size != self.size {
            return Err(ModelFilesError::Size {
                path: path.to_owned(),
                expected: self.size,
            });
        }
        Ok(())
    }
}

const REVISION: &str = "54c84674b9493639220a4762db2ce261a61daa4d";
const FILES: &[ModelFile] = &[
    ModelFile {
        name: "config.json",
        size: 200,
        checksum: "daa72b103b89a3fe0a5620710f518b5723347301a0142eef7b0413600382fa9a",
    },
    ModelFile {
        name: "tokenizer.json",
        size: 718_504,
        checksum: "37cd76732f3877bd1863b9dbc209984ebd70f8361e4e322f8d06426848e0ced1",
    },
    ModelFile {
        name: "model.safetensors",
        size: 30_720_088,
        checksum: "e10d60e7e4b2cbaafaf3282f1eec108b597047f8013088f77178aa2ef0055866",
    },
];

pub fn prepare(override_dir: Option<&Path>) -> Result<PathBuf, ModelFilesError> {
    let agent = OnceCell::new();
    prepare_with(override_dir, cache_directory, FILES, |name| {
        fetch_model_file(agent.get_or_init(download_agent), name)
    })
}

fn prepare_with<R: Read>(
    override_dir: Option<&Path>,
    cache: impl FnOnce() -> Option<PathBuf>,
    files: &[ModelFile],
    fetch: impl FnMut(&'static str) -> Result<R, ModelFilesError>,
) -> Result<PathBuf, ModelFilesError> {
    if let Some(directory) = override_dir {
        verify(directory, files)?;
        return Ok(directory.to_owned());
    }
    prepare_in(
        &cache().ok_or(ModelFilesError::NoCacheDirectory)?,
        files,
        fetch,
    )
}

fn cache_directory() -> Option<PathBuf> {
    let home = || env::home_dir().filter(|path| path.is_absolute());
    if cfg!(target_os = "macos") {
        return home().map(|path| path.join("Library/Caches"));
    }
    let variable = if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "XDG_CACHE_HOME"
    };
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            home().map(|path| {
                path.join(if cfg!(windows) {
                    "AppData/Local"
                } else {
                    ".cache"
                })
            })
        })
}

fn download_agent() -> ureq::Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .max_redirects(5)
        .max_response_header_size(32 * 1024)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_read(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(20 * 60)))
        .build()
        .into()
}

fn fetch_model_file(
    agent: &ureq::Agent,
    name: &'static str,
) -> Result<ureq::BodyReader<'static>, ModelFilesError> {
    let url = format!("https://huggingface.co/minishlab/blink-8M/resolve/{REVISION}/{name}");
    let _ = writeln!(io::stderr().lock(), "Downloading Blink-8M: {name}");
    let response = agent
        .get(&url)
        .call()
        .and_then(|response| {
            if response.status() == StatusCode::OK {
                Ok(response)
            } else {
                Err(ureq::Error::StatusCode(response.status().as_u16()))
            }
        })
        .map_err(|source| ModelFilesError::Download { name, source })?;
    Ok(response.into_body().into_reader())
}

fn prepare_in<R: Read>(
    cache: &Path,
    files: &[ModelFile],
    fetch: impl FnMut(&'static str) -> Result<R, ModelFilesError>,
) -> Result<PathBuf, ModelFilesError> {
    let model = cache.join("rutter/blink-8M");
    let directory = model.join(REVISION);
    if verify(&directory, files).is_ok() {
        return Ok(directory);
    }
    fs::create_dir_all(&model).map_err(write_error(&model))?;
    let lock_path = model.join(format!(".{REVISION}.lock"));
    let lock_error = |source| ModelFilesError::Lock {
        path: lock_path.clone(),
        source,
    };
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(lock_error)?;
    lock.lock().map_err(lock_error)?;
    if verify(&directory, files).is_ok() {
        return Ok(directory);
    }

    let staging = model.join(format!(".{REVISION}.partial"));
    remove_directory(&staging)?;
    fs::create_dir(&staging).map_err(write_error(&staging))?;
    let result = download(&staging, files, fetch)
        .and_then(|()| verify(&staging, files))
        .and_then(|()| remove_directory(&directory))
        .and_then(|()| fs::rename(&staging, &directory).map_err(write_error(&directory)));
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result?;
    Ok(directory)
}

fn download<R: Read>(
    directory: &Path,
    files: &[ModelFile],
    mut fetch: impl FnMut(&'static str) -> Result<R, ModelFilesError>,
) -> Result<(), ModelFilesError> {
    for file in files {
        let limit = file.size + 1;
        let mut input = BufReader::with_capacity(16 * 1024, fetch(file.name)?.take(limit));
        let path = directory.join(file.name);
        let mut output = File::create(&path).map_err(write_error(&path))?;
        loop {
            let bytes = input
                .fill_buf()
                .map_err(|source| ModelFilesError::DownloadBody {
                    name: file.name,
                    source,
                })?;
            if bytes.is_empty() {
                break;
            }
            output.write_all(bytes).map_err(write_error(&path))?;
            let count = bytes.len();
            input.consume(count);
        }
        file.check_size(&path, limit - input.get_ref().limit())?;
    }
    Ok(())
}

fn remove_directory(path: &Path) -> Result<(), ModelFilesError> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(write_error(path)(source)),
    }
}

fn write_error(path: &Path) -> impl Fn(io::Error) -> ModelFilesError + '_ {
    |source| ModelFilesError::Write {
        path: path.to_owned(),
        source,
    }
}

fn verify(directory: &Path, files: &[ModelFile]) -> Result<(), ModelFilesError> {
    for file in files {
        let path = directory.join(file.name);
        let read_error = |source| ModelFilesError::Read {
            path: path.clone(),
            source,
        };
        if !fs::metadata(&path).map_err(read_error)?.is_file() {
            return Err(ModelFilesError::NotAFile { path });
        }
        let mut input = File::open(&path).map_err(read_error)?.take(file.size + 1);
        let mut digest = Sha256::new();
        let size = io::copy(&mut input, &mut digest).map_err(read_error)?;
        file.check_size(&path, size)?;
        if format!("{:x}", digest.finalize()) != file.checksum {
            return Err(ModelFilesError::Checksum { path });
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn downloader_uses_platform_trust_with_a_client_scoped_crypto_provider() {
    let agent = download_agent();
    let tls = agent.config().tls_config();
    assert!(matches!(tls.root_certs(), RootCerts::PlatformVerifier));
    assert!(tls.unversioned_rustls_crypto_provider().is_some());
}

#[cfg(test)]
#[test]
fn downloader_allows_slow_transfers_but_limits_stalls() {
    let agent = download_agent();
    let config = agent.config();
    assert_eq!(config.timeouts().global, Some(Duration::from_secs(20 * 60)));
    assert_eq!(config.timeouts().connect, Some(Duration::from_secs(10)));
    assert_eq!(config.timeout_per_read(), Some(Duration::from_secs(20)));
}
