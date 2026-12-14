use super::*;

/// A folder of the test's own, removed as it ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("uwui-channel-grants-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("state").join("grants.kdl")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn token() -> Token {
    Token::generate().expect("random bits")
}

const EXECUTABLE: &str = "/usr/bin/an-mcp-server";

/// A grant kept is proved by its secret from its executable, read back from its file, which holds
/// its hash alone, and forgotten; another secret, or another executable, proves none.
#[test]
fn a_program_s_grant_is_kept_hashed_and_proved_from_its_executable() {
    let folder = Folder::new("program");
    let mut grants = Grants::open(folder.file()).expect("no file yet");
    assert!(grants.is_empty());
    let grant = token();
    grants
        .grant(&grant, EXECUTABLE, "claude \"code\"", "slime-mcp")
        .expect("written");
    let text = fs::read_to_string(folder.file()).expect("the file");
    assert!(text.starts_with("version 1\n"), "{text}");
    assert!(
        !text.contains(&grant.to_string()),
        "the secret is never kept"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(folder.file())
            .expect("its metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let read = Grants::open(folder.file()).expect("read back");
    let proved = read
        .proves(&grant.to_string(), Some(EXECUTABLE))
        .expect("proved");
    assert_eq!(proved.agent, "claude \"code\"");
    assert_eq!(proved.client, "slime-mcp");
    assert!(
        read.proves(&grant.to_string().to_uppercase(), Some(EXECUTABLE))
            .is_some()
    );
    assert!(
        read.proves(&grant.to_string(), Some("/usr/bin/other"))
            .is_none()
    );
    assert!(read.proves(&grant.to_string(), None).is_none());
    assert!(
        read.proves(&token().to_string(), Some(EXECUTABLE))
            .is_none()
    );
    assert!(read.proves("", Some(EXECUTABLE)).is_none());
    let mut read = read;
    let granted = read
        .proves(&grant.to_string(), Some(EXECUTABLE))
        .cloned()
        .expect("proved");
    read.forget(&granted).expect("written");
    assert!(
        Grants::open(folder.file())
            .expect("read back")
            .proves(&grant.to_string(), Some(EXECUTABLE))
            .is_none()
    );
}

/// Past the most grants, the oldest is forgotten.
#[test]
fn a_program_keeps_its_newest_grants() {
    let mut grants = Grants::for_the_run();
    let first = token();
    grants.grant(&first, EXECUTABLE, "a", "b").expect("kept");
    for _ in 1..MAX_GRANTS {
        grants.grant(&token(), EXECUTABLE, "a", "b").expect("kept");
    }
    assert!(
        grants
            .proves(&first.to_string(), Some(EXECUTABLE))
            .is_some()
    );
    grants.grant(&token(), EXECUTABLE, "a", "b").expect("kept");
    assert_eq!(grants.len(), MAX_GRANTS);
    assert!(
        grants
            .proves(&first.to_string(), Some(EXECUTABLE))
            .is_none()
    );
}

/// A document of a later version is refused, naming both, and never written over; one without
/// its version reads as version 1; one that is not of grants is refused.
#[test]
fn a_later_or_malformed_document_is_refused_and_left_as_it_is() {
    let folder = Folder::new("versions");
    fs::create_dir_all(folder.file().parent().expect("a folder")).expect("made");
    let later = "version 2\ngrant \"x\" executable=a agent=b client=c\n";
    fs::write(folder.file(), later).expect("written");
    let error = Grants::open(folder.file()).expect_err("refused");
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("version 2"), "{error}");
    assert!(error.to_string().contains("version 1"), "{error}");
    assert!(Keys::open(folder.file()).is_err());
    assert_eq!(fs::read_to_string(folder.file()).expect("kept"), later);
    let hash = blake3::hash(b"x").to_hex();
    fs::write(
        folder.file(),
        format!("grant \"{hash}\" executable=a agent=b client=c\n"),
    )
    .expect("written");
    assert_eq!(Grants::open(folder.file()).expect("version 1").len(), 1);
    for wrong in [
        "grant \"zz\" executable=a agent=b client=c",
        &format!("grant \"{hash}\" agent=b client=c"),
        "theme dark",
        &format!("grant \"{hash}\" executable=a agent=b client=c\nversion 1"),
        "version x",
        "grant {",
    ] {
        fs::write(folder.file(), wrong).expect("written");
        assert_eq!(
            Grants::open(folder.file()).expect_err(wrong).kind(),
            io::ErrorKind::InvalidData,
            "{wrong}"
        );
    }
    fs::write(folder.file(), vec![b' '; (MAX_DOCUMENT + 1) as usize]).expect("written");
    assert!(Grants::open(folder.file()).is_err(), "too large");
}

/// A tool keeps each grant whole, by program and agent, one for each, and forgets it.
#[test]
fn a_tool_keeps_its_grants_by_program_and_agent() {
    let folder = Folder::new("tool");
    let mut keys = Keys::open(folder.file()).expect("no file yet");
    let (first, second) = (token(), token());
    keys.keep("interface", "claude", first).expect("written");
    keys.keep("interface", "claude", second.clone())
        .expect("written");
    keys.keep("editor", "claude", token()).expect("written");
    let read = Keys::open(folder.file()).expect("read back");
    assert_eq!(
        read.grant("interface", "claude").map(Token::to_string),
        Some(second.to_string()),
        "the newest in place of the first"
    );
    assert!(read.grant("interface", "codex").is_none());
    let mut read = read;
    read.forget("interface", "claude").expect("written");
    let read = Keys::open(folder.file()).expect("read back");
    assert!(read.grant("interface", "claude").is_none());
    assert!(read.grant("editor", "claude").is_some());
}
