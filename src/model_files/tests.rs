use super::*;
use std::fs;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

#[test]
fn missing_override_identifies_the_missing_file() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("config.json");

    assert!(matches!(
        prepare(Some(directory.path())),
        Err(ModelFilesError::Read { path, source })
            if path == missing && source.kind() == io::ErrorKind::NotFound
    ));
}

#[test]
fn override_rejects_a_directory_in_place_of_a_model_file() {
    let directory = tempfile::tempdir().unwrap();
    let not_a_file = directory.path().join("config.json");
    fs::create_dir(&not_a_file).unwrap();

    assert!(matches!(
        prepare(Some(directory.path())),
        Err(ModelFilesError::NotAFile { path }) if path == not_a_file
    ));
}

#[test]
fn downloader_rejects_plain_http() {
    let result = download_agent()
        .get("http://127.0.0.1:0")
        .config()
        .proxy(None)
        .build()
        .call();

    assert!(matches!(result, Err(ureq::Error::RequireHttpsOnly(_))));
}

const TEST_FILES: &[ModelFile] = &[
    ModelFile {
        name: "config.json",
        size: 3,
        checksum: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    },
    ModelFile {
        name: "tokenizer.json",
        size: 3,
        checksum: "a665a45920422f9d417e4867efdc4fb8a04a1f3fff1fa07e998e86f7f7a27ae3",
    },
    ModelFile {
        name: "model.safetensors",
        size: 3,
        checksum: "3608bca1e44ea6c4d268eb6db02260269892c0b42b86bbf1e77a6fa16c3c9282",
    },
];

fn test_body(name: &str) -> &'static [u8] {
    match name {
        "config.json" => b"abc",
        "tokenizer.json" => b"123",
        "model.safetensors" => b"xyz",
        _ => panic!("unexpected file: {name}"),
    }
}

#[test]
fn verified_override_does_not_resolve_a_cache_or_fetch() {
    let local = tempfile::tempdir().unwrap();
    for file in TEST_FILES {
        fs::write(local.path().join(file.name), test_body(file.name)).unwrap();
    }

    let result = prepare_with(
        Some(local.path()),
        || panic!("unexpected cache lookup"),
        TEST_FILES,
        |_| -> Result<&[u8], _> { panic!("unexpected fetch") },
    );

    assert_eq!(result.unwrap(), local.path());
}

#[test]
fn cold_cache_downloads_the_complete_pinned_revision() {
    let cache = tempfile::tempdir().unwrap();
    let mut requested = Vec::new();

    let directory = prepare_in(cache.path(), TEST_FILES, |name| {
        requested.push(name);
        Ok(test_body(name))
    })
    .unwrap();

    assert_eq!(
        directory,
        cache
            .path()
            .join("rutter/blink-8M/54c84674b9493639220a4762db2ce261a61daa4d")
    );
    assert_eq!(
        requested,
        ["config.json", "tokenizer.json", "model.safetensors"]
    );
    for file in TEST_FILES {
        assert_eq!(
            fs::read(directory.join(file.name)).unwrap(),
            test_body(file.name)
        );
    }
}

#[test]
fn warm_cache_reuses_verified_files_without_fetching() {
    let cache = tempfile::tempdir().unwrap();
    let directory = cache.path().join("rutter/blink-8M").join(REVISION);
    fs::create_dir_all(&directory).unwrap();
    for file in TEST_FILES {
        fs::write(directory.join(file.name), test_body(file.name)).unwrap();
    }

    let result = prepare_in(cache.path(), TEST_FILES, |name| -> Result<&[u8], _> {
        panic!("unexpected fetch: {name}");
    });

    assert_eq!(result.unwrap(), directory);
}

#[test]
fn existing_cache_with_a_bad_checksum_is_replaced() {
    let cache = tempfile::tempdir().unwrap();
    let directory = cache.path().join("rutter/blink-8M").join(REVISION);
    fs::create_dir_all(&directory).unwrap();
    for file in TEST_FILES {
        fs::write(directory.join(file.name), test_body(file.name)).unwrap();
    }
    let corrupt = directory.join("tokenizer.json");
    fs::write(&corrupt, test_body("config.json")).unwrap();

    let result = prepare_in(cache.path(), TEST_FILES, |name| Ok(test_body(name)));

    assert_eq!(result.unwrap(), directory);
    assert_eq!(fs::read(corrupt).unwrap(), test_body("tokenizer.json"));
}

#[test]
fn interrupted_download_leaves_no_revision_and_can_be_retried() {
    struct Disconnect;
    impl Read for Disconnect {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::ConnectionReset.into())
        }
    }

    let cache = tempfile::tempdir().unwrap();
    let directory = cache.path().join("rutter/blink-8M").join(REVISION);
    let error = prepare_in(
        cache.path(),
        TEST_FILES,
        |name| -> Result<Box<dyn Read>, _> {
            if name == "model.safetensors" {
                return Ok(Box::new(test_body(name).chain(Disconnect)));
            }
            Ok(Box::new(test_body(name)))
        },
    )
    .unwrap_err();

    assert!(
        matches!(error, ModelFilesError::DownloadBody { name: "model.safetensors", source }
        if source.kind() == io::ErrorKind::ConnectionReset)
    );
    assert!(!directory.exists());
    assert_eq!(
        prepare_in(cache.path(), TEST_FILES, |name| Ok(test_body(name))).unwrap(),
        directory
    );
}

#[test]
fn retry_does_not_publish_files_left_by_an_abandoned_download() {
    let cache = tempfile::tempdir().unwrap();
    let staging = cache
        .path()
        .join("rutter/blink-8M")
        .join(format!(".{REVISION}.partial"));
    fs::create_dir_all(&staging).unwrap();
    let leftover = "abandoned.part";
    fs::write(staging.join(leftover), [0]).unwrap();

    let directory = prepare_in(cache.path(), TEST_FILES, |name| Ok(test_body(name))).unwrap();

    assert!(!directory.join(leftover).exists());
    assert!(!staging.exists());
}

#[test]
fn download_with_wrong_checksum_is_not_published() {
    let cache = tempfile::tempdir().unwrap();
    let directory = cache.path().join("rutter/blink-8M").join(REVISION);
    let result = prepare_in(cache.path(), TEST_FILES, |name| {
        if name == "model.safetensors" {
            return Ok(test_body("config.json"));
        }
        Ok(test_body(name))
    });

    assert!(matches!(result, Err(ModelFilesError::Checksum { path })
        if path.ends_with("model.safetensors")));
    assert!(!directory.exists());
}

#[test]
fn download_stops_reading_when_a_body_exceeds_the_pinned_size() {
    struct OversizedBody(bool);
    impl Read for OversizedBody {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            assert!(!self.0, "read beyond the size limit");
            self.0 = true;
            let count = buffer.len().min(4);
            buffer[..count].fill(0);
            Ok(count)
        }
    }

    let cache = tempfile::tempdir().unwrap();
    let result = prepare_in(cache.path(), TEST_FILES, |_| Ok(OversizedBody(false)));

    assert!(
        matches!(result, Err(ModelFilesError::Size { path, expected: 3 })
        if path.ends_with("config.json"))
    );
}

#[test]
fn short_download_stops_before_requesting_any_later_model_files() {
    let cache = tempfile::tempdir().unwrap();
    let mut requested = Vec::new();
    let result = prepare_in(cache.path(), TEST_FILES, |name| {
        requested.push(name);
        Ok(&b"ab"[..])
    });

    assert!(
        matches!(result, Err(ModelFilesError::Size { path, expected: 3 })
        if path.ends_with("config.json"))
    );
    assert_eq!(requested, ["config.json"]);
}

#[test]
fn concurrent_first_use_waits_for_one_complete_download() {
    let cache = tempfile::tempdir().unwrap();
    let root = cache.path();
    let directory = root.join("rutter/blink-8M").join(REVISION);
    let (paused, wait_for_pause) = mpsc::channel();
    let (resume, wait_for_resume) = mpsc::channel();
    let (started, wait_for_start) = mpsc::channel();
    let (finished, wait_for_finish) = mpsc::channel();

    thread::scope(|threads| {
        let first = threads.spawn(move || {
            prepare_in(root, TEST_FILES, |name| {
                if name == "model.safetensors" {
                    paused.send(()).unwrap();
                    wait_for_resume
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap();
                }
                Ok(test_body(name))
            })
        });
        wait_for_pause.recv_timeout(Duration::from_secs(5)).unwrap();

        let second = threads.spawn(move || {
            let mut requested = Vec::new();
            started.send(()).unwrap();
            let result = prepare_in(root, TEST_FILES, |name| {
                requested.push(name);
                Ok(test_body(name))
            });
            finished.send(()).unwrap();
            (result, requested)
        });
        wait_for_start.recv_timeout(Duration::from_secs(5)).unwrap();
        let second_while_first_paused = wait_for_finish.recv_timeout(Duration::from_millis(100));
        let published_while_first_paused = directory.exists();
        resume.send(()).unwrap();

        assert_eq!(second_while_first_paused, Err(RecvTimeoutError::Timeout));
        assert!(!published_while_first_paused);
        assert_eq!(first.join().unwrap().unwrap(), directory);
        let (second, requested) = second.join().unwrap();
        assert!(requested.is_empty());
        assert_eq!(second.unwrap(), directory);
    });
}

#[test]
fn override_rejects_a_model_file_with_the_wrong_checksum() {
    let directory = tempfile::tempdir().unwrap();
    let corrupt = directory.path().join("config.json");
    fs::write(&corrupt, [0; 200]).unwrap();

    assert!(matches!(
        prepare(Some(directory.path())),
        Err(ModelFilesError::Checksum { path }) if path == corrupt
    ));
}
