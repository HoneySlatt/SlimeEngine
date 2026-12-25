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
        .grant(
            &grant,
            EXECUTABLE,
            "claude \"code\"",
            "slime-mcp",
            Level::Act,
        )
        .expect("written");
    let text = fs::read_to_string(folder.file()).expect("the file");
    assert!(text.starts_with("version 2\n"), "{text}");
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
    assert_eq!(proved.level(), Level::Act);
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
    grants
        .grant(&first, EXECUTABLE, "a", "b", Level::Act)
        .expect("kept");
    for _ in 1..MAX_GRANTS {
        grants
            .grant(&token(), EXECUTABLE, "a", "b", Level::Act)
            .expect("kept");
    }
    assert!(
        grants
            .proves(&first.to_string(), Some(EXECUTABLE))
            .is_some()
    );
    grants
        .grant(&token(), EXECUTABLE, "a", "b", Level::Act)
        .expect("kept");
    assert_eq!(grants.len(), MAX_GRANTS);
    assert!(
        grants
            .proves(&first.to_string(), Some(EXECUTABLE))
            .is_none()
    );
}

/// A document of a later version is refused, naming both, and never written over; one that is not
/// of grants is refused.
#[test]
fn a_later_or_malformed_document_is_refused_and_left_as_it_is() {
    let folder = Folder::new("versions");
    fs::create_dir_all(folder.file().parent().expect("a folder")).expect("made");
    let later = "version 3\ngrant \"x\" executable=a agent=b client=c level=act\n";
    fs::write(folder.file(), later).expect("written");
    let error = Grants::open(folder.file()).expect_err("refused");
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("version 3"), "{error}");
    assert!(error.to_string().contains("version 2"), "{error}");
    assert!(Keys::open(folder.file()).is_err());
    assert_eq!(fs::read_to_string(folder.file()).expect("kept"), later);
    let hash = blake3::hash(b"x").to_hex();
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
    // Another run's tool keeps one too: neither writes back the other's old list.
    let mut other = Keys::open(folder.file()).expect("read");
    let mut read = read;
    other.keep("world", "codex", token()).expect("written");
    read.keep("widgets", "claude", token()).expect("written");
    let read = Keys::open(folder.file()).expect("read back");
    for (program, agent) in [
        ("interface", "claude"),
        ("editor", "claude"),
        ("world", "codex"),
        ("widgets", "claude"),
    ] {
        assert!(read.grant(program, agent).is_some(), "{program} {agent}");
    }
}

/// Two runs of one program share its grants: a grant that the person forgot in one stays
/// forgotten when the other writes its grants, and the other's new grant is kept.
#[test]
fn a_grant_forgotten_in_one_run_stays_forgotten_when_another_run_writes() {
    let folder = Folder::new("runs");
    let (forgotten, kept) = (token(), token());
    Grants::open(folder.file())
        .expect("no file yet")
        .grant(&forgotten, EXECUTABLE, "claude", "slime-mcp", Level::Act)
        .expect("written");
    let mut first = Grants::open(folder.file()).expect("read");
    let mut second = Grants::open(folder.file()).expect("read");
    let granted = first
        .proves(&forgotten.to_string(), Some(EXECUTABLE))
        .cloned()
        .expect("granted");
    first.forget(&granted).expect("written");
    second
        .grant(&kept, EXECUTABLE, "codex", "slime-mcp", Level::Act)
        .expect("written");
    let read = Grants::open(folder.file()).expect("read back");
    assert!(
        read.proves(&forgotten.to_string(), Some(EXECUTABLE))
            .is_none(),
        "forgotten"
    );
    assert!(read.proves(&kept.to_string(), Some(EXECUTABLE)).is_some());
    assert!(
        second
            .proves(&forgotten.to_string(), Some(EXECUTABLE))
            .is_none(),
        "the other run forgot it too as it wrote"
    );
}

/// The program's grants as version 1 wrote them, without a level, with its version or without.
fn version_1(grant: &Token, headed: bool) -> String {
    let hash = blake3::hash(grant.to_string().as_bytes()).to_hex();
    let version = if headed { "version 1\n" } else { "" };
    format!("{version}grant \"{hash}\" executable=\"{EXECUTABLE}\" agent=claude client=slime-mcp\n")
}

/// The grants at `folder`, written as `text`.
fn written(folder: &Folder, text: &str) -> Grants {
    fs::create_dir_all(folder.file().parent().expect("a folder")).expect("made");
    fs::write(folder.file(), text).expect("written");
    Grants::open(folder.file()).expect("read")
}

/// The level at which `grants` let in whom `grant` proves.
fn level(grants: &Grants, grant: &Token) -> Option<Level> {
    grants
        .proves(&grant.to_string(), Some(EXECUTABLE))
        .map(Granted::level)
}

/// A document of version 1 is read, each of its grants letting its agent look alone; it stays as
/// it is until a change, which writes it at version 2 with its grants whole.
#[test]
fn grants_of_version_1_let_look_and_none_is_lost() {
    for headed in [true, false] {
        let folder = Folder::new(&format!("version-1-{headed}"));
        let (old, new) = (token(), token());
        let text = version_1(&old, headed);
        let mut grants = written(&folder, &text);
        assert_eq!(level(&grants, &old), Some(Level::Look));
        assert_eq!(fs::read_to_string(folder.file()).expect("kept"), text);
        grants
            .grant(&new, EXECUTABLE, "codex", "slime-mcp", Level::Act)
            .expect("written");
        let text = fs::read_to_string(folder.file()).expect("the file");
        assert!(text.starts_with("version 2\n"), "{text}");
        let read = Grants::open(folder.file()).expect("read back");
        assert_eq!(level(&read, &old), Some(Level::Look));
        assert_eq!(level(&read, &new), Some(Level::Act));
    }
}

/// A level of a later version, or wider than the person lends, lets its agent look alone, and its
/// word is written back as it was until the person lowers that agent.
#[test]
fn a_level_unknown_lets_look_and_its_word_is_kept() {
    for word in ["edit", "everything", ""] {
        let folder = Folder::new(&format!("unknown-{word}"));
        let old = token();
        let text = version_1(&old, true)
            .replace("version 1", "version 2")
            .replace("slime-mcp", &format!("slime-mcp level=\"{word}\""));
        let mut grants = written(&folder, &text);
        assert_eq!(level(&grants, &old), Some(Level::Look), "{word}");
        grants
            .grant(&token(), EXECUTABLE, "codex", "slime-mcp", Level::Act)
            .expect("written");
        let kept = Grants::open(folder.file()).expect("read back");
        assert_eq!(kept.granted[0].level, word);
        grants
            .lower(&named("claude"), &named("slime-mcp"), &[])
            .expect("written");
        let lowered = Grants::open(folder.file()).expect("read back");
        assert_eq!(lowered.granted[0].level, "look");
        assert_eq!(lowered.granted[1].level(), Level::Act, "another agent's");
    }
}

fn named(name: &str) -> Named {
    Named::new(name, "2")
}

/// A lowering holds for each grant of that agent and client, whatever their versions, one that
/// another run gave meanwhile included, and for the grant that let the agent in under other names;
/// it is kept in the document, and one that changes nothing writes nothing.
#[test]
fn a_lowering_is_kept_with_every_grant_of_the_agent() {
    let folder = Folder::new("lowered");
    let (own, renamed, other) = (token(), token(), token());
    let mut grants = Grants::open(folder.file()).expect("no file yet");
    for (grant, agent) in [(&renamed, "before"), (&other, "codex")] {
        grants
            .grant(grant, EXECUTABLE, agent, "slime-mcp", Level::Act)
            .expect("written");
    }
    let let_in = grants
        .proves(&renamed.to_string(), Some(EXECUTABLE))
        .cloned()
        .expect("granted");
    Grants::open(folder.file())
        .expect("another run")
        .grant(&own, EXECUTABLE, "claude", "slime-mcp", Level::Act)
        .expect("written");
    let lower = |grants: &mut Grants| {
        grants
            .lower(
                &named("claude"),
                &named("slime-mcp"),
                std::slice::from_ref(&let_in),
            )
            .expect("written");
    };
    lower(&mut grants);
    for read in [&grants, &Grants::open(folder.file()).expect("read back")] {
        assert_eq!(level(read, &own), Some(Level::Look), "another run's");
        assert_eq!(level(read, &renamed), Some(Level::Look), "let it in");
        assert_eq!(level(read, &other), Some(Level::Act), "another agent's");
        assert_eq!(read.kept(&let_in).map(Granted::level), Some(Level::Look));
    }
    fs::remove_file(folder.file()).expect("removed");
    let mut looks = grants;
    looks.granted.retain(|each| each.level() == Level::Look);
    lower(&mut looks);
    assert!(
        !folder.file().exists(),
        "nothing to change, nothing written"
    );
}
