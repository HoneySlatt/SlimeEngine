//! The grants that the person gives agents by *Always allow this agent*: kept hashed by the program,
//! kept whole by the tool, each in a document of uwui's
//! (`docs/adr/0333-m6d9a3a2c2-cut-in-two-grants-hashed-by-blake3-in-kdl-refuse-first-the-persons-actions-the-hosts.md`).
//!
//! Both are KDL, their first node `version 1`, each grant a node `grant`. A document without the
//! node reads as version 1; one of a later version is refused, naming both, and never written
//! over. Each is written whole or not at all: a file beside it, of mode 0600 on Unix, synced,
//! then renamed over it.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::token::Token;

/// The version of the grants' documents that this crate reads and writes.
pub const GRANTS_VERSION: u32 = 1;

/// The most grants that a document keeps: past it, the oldest is forgotten as a new one comes.
pub const MAX_GRANTS: usize = 256;

/// The most bytes of a grants' document that is read: a larger one is refused.
const MAX_DOCUMENT: u64 = 1 << 20;

/// The grants that a program keeps, each as the hash of its secret by BLAKE3, with the executable
/// that the system named as the person gave it, and the agent and its client as they named
/// themselves. A hello whose secret hashes to one of them, from that executable, is welcomed
/// without a prompt ([`Grants::proves`]).
///
/// It is read from its file once ([`Grants::open`]), and written back whole at each change.
#[derive(Debug, Default)]
pub struct Grants {
    /// Where they are kept; none for grants of the run alone.
    path: Option<PathBuf>,
    granted: Vec<Granted>,
}

/// A grant that a program keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Granted {
    /// The hash of its secret, by BLAKE3.
    hash: [u8; 32],
    /// The executable that the system named as the person gave it.
    pub executable: String,
    /// The agent, as it named itself.
    pub agent: String,
    /// Its client, as it named itself.
    pub client: String,
}

impl Grants {
    /// Grants kept for the run alone, written nowhere: a program that has no state directory, or
    /// whose grants' file cannot be read.
    pub fn for_the_run() -> Self {
        Self::default()
    }

    /// The grants kept at `path`, none where no file lies there yet; written back there at each
    /// change.
    ///
    /// # Errors
    ///
    /// When the file cannot be read, past 1 MiB, or is not a grants' document of a version that
    /// this crate reads, `InvalidData`, saying why: the caller keeps the run's grants alone then
    /// ([`Grants::for_the_run`]), and the file is left as it is.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let granted = match read_document(&path)? {
            None => Vec::new(),
            Some(text) => read_grants(
                &text,
                "the program's grants",
                &["executable", "agent", "client"],
            )?
            .into_iter()
            .map(|fields| {
                let [hash, executable, agent, client] = <[String; 4]>::try_from(fields)
                    .map_err(|_| invalid("the program's grants: a grant of other fields"))?;
                Ok(Granted {
                    hash: hash_of_text(&hash)?,
                    executable,
                    agent,
                    client,
                })
            })
            .collect::<io::Result<_>>()?,
        };
        Ok(Self {
            path: Some(path),
            granted,
        })
    }

    /// The grant that `secret` proves, given by a process whose executable the system names
    /// `executable`: its hash compared with each grant's in a time that does not depend on where
    /// they differ. None for a secret that is not a grant's, or a grant given to another
    /// executable.
    pub fn proves(&self, secret: &str, executable: Option<&str>) -> Option<&Granted> {
        let secret = secret.parse::<Token>().ok()?;
        let hash = blake3::hash(secret.to_string().as_bytes());
        let executable = executable?;
        self.granted
            .iter()
            .find(|granted| hash == blake3::Hash::from_bytes(granted.hash))
            .filter(|granted| granted.executable == executable)
    }

    /// Keeps `grant` for `agent` and `client` from `executable`, forgetting the oldest past
    /// [`MAX_GRANTS`], and writes the grants back.
    ///
    /// # Errors
    ///
    /// When they cannot be written: the grant is kept for the run still.
    pub fn grant(
        &mut self,
        grant: &Token,
        executable: &str,
        agent: &str,
        client: &str,
    ) -> io::Result<()> {
        if self.granted.len() >= MAX_GRANTS {
            self.granted.remove(0);
        }
        self.granted.push(Granted {
            hash: *blake3::hash(grant.to_string().as_bytes()).as_bytes(),
            executable: executable.to_owned(),
            agent: agent.to_owned(),
            client: client.to_owned(),
        });
        self.write()
    }

    /// Forgets `granted`, as the person asks from the mark, and writes the grants back.
    ///
    /// # Errors
    ///
    /// When they cannot be written: the grant is forgotten for the run still.
    pub fn forget(&mut self, granted: &Granted) -> io::Result<()> {
        self.granted.retain(|each| each != granted);
        self.write()
    }

    /// How many grants it keeps.
    pub fn len(&self) -> usize {
        self.granted.len()
    }

    /// Whether it keeps none.
    pub fn is_empty(&self) -> bool {
        self.granted.is_empty()
    }

    fn write(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut text = format!("version {GRANTS_VERSION}\n");
        for granted in &self.granted {
            let hash = blake3::Hash::from_bytes(granted.hash).to_hex();
            write_grant(
                &mut text,
                &hash,
                &[
                    ("executable", &granted.executable),
                    ("agent", &granted.agent),
                    ("client", &granted.client),
                ],
            );
        }
        write_whole(path, &text)
    }
}

/// The grants that a tool keeps, each whole, as it gives it in its hello: for a program, as its
/// socket or pipe names it ([`Found::program`](crate::Found::program)), and an agent, as it names
/// itself.
#[derive(Debug)]
pub struct Keys {
    path: PathBuf,
    keys: Vec<Key>,
}

#[derive(Debug)]
struct Key {
    program: String,
    agent: String,
    grant: Token,
}

impl Keys {
    /// The grants kept at `path`, none where no file lies there yet; written back there at each
    /// change, of mode 0600 on Unix.
    ///
    /// # Errors
    ///
    /// As [`Grants::open`].
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let keys = match read_document(&path)? {
            None => Vec::new(),
            Some(text) => read_grants(&text, "the tool's grants", &["program", "agent"])?
                .into_iter()
                .map(|fields| {
                    let [grant, program, agent] = <[String; 3]>::try_from(fields)
                        .map_err(|_| invalid("the tool's grants: a grant of other fields"))?;
                    let grant = grant
                        .parse()
                        .map_err(|_| invalid("the tool's grants hold a grant that is not one"))?;
                    Ok(Key {
                        program,
                        agent,
                        grant,
                    })
                })
                .collect::<io::Result<_>>()?,
        };
        Ok(Self { path, keys })
    }

    /// The grant kept for `agent` on `program`, if one is.
    pub fn grant(&self, program: &str, agent: &str) -> Option<&Token> {
        self.keys
            .iter()
            .find(|key| key.program == program && key.agent == agent)
            .map(|key| &key.grant)
    }

    /// Keeps `grant` for `agent` on `program`, in place of one kept before, forgetting the oldest
    /// past [`MAX_GRANTS`], and writes the grants back.
    ///
    /// # Errors
    ///
    /// When they cannot be written: the grant is kept for the run still.
    pub fn keep(&mut self, program: &str, agent: &str, grant: Token) -> io::Result<()> {
        self.keys
            .retain(|key| key.program != program || key.agent != agent);
        if self.keys.len() >= MAX_GRANTS {
            self.keys.remove(0);
        }
        self.keys.push(Key {
            program: program.to_owned(),
            agent: agent.to_owned(),
            grant,
        });
        self.write()
    }

    /// Forgets the grant kept for `agent` on `program`, which the program no longer takes, and
    /// writes the grants back.
    ///
    /// # Errors
    ///
    /// When they cannot be written.
    pub fn forget(&mut self, program: &str, agent: &str) -> io::Result<()> {
        self.keys
            .retain(|key| key.program != program || key.agent != agent);
        self.write()
    }

    fn write(&self) -> io::Result<()> {
        let mut text = format!("version {GRANTS_VERSION}\n");
        for key in &self.keys {
            write_grant(
                &mut text,
                &key.grant.to_string(),
                &[("program", &key.program), ("agent", &key.agent)],
            );
        }
        write_whole(&self.path, &text)
    }
}

fn invalid(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

/// The text at `path`, none where no file lies there.
fn read_document(path: &Path) -> io::Result<Option<String>> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut text = String::new();
    io::Read::read_to_string(&mut io::Read::take(&file, MAX_DOCUMENT + 1), &mut text)?;
    if text.len() as u64 > MAX_DOCUMENT {
        return Err(invalid(format!(
            "{} holds more than {MAX_DOCUMENT} bytes",
            path.display()
        )));
    }
    Ok(Some(text))
}

/// The grants of `text`, a document of `what`: each its argument, then its properties `names`, in
/// their order; refused when its version is later, or a node is not a grant written so.
fn read_grants(text: &str, what: &str, names: &[&str]) -> io::Result<Vec<Vec<String>>> {
    let document = uwui_kdl::read(text).map_err(|error| invalid(format!("{what}: {error}")))?;
    let mut grants = Vec::new();
    for (at, node) in document.nodes().enumerate() {
        let name = node.name().text();
        if name == "version" {
            let version = node
                .arguments()
                .next()
                .and_then(|entry| match entry.value() {
                    uwui_kdl::Value::Number(number) => number.to_i64(),
                    _ => None,
                });
            match version {
                _ if at != 0 => return Err(invalid(format!("{what}: `version` comes first"))),
                Some(version) if version == i64::from(GRANTS_VERSION) => continue,
                Some(version) if version > i64::from(GRANTS_VERSION) => {
                    return Err(invalid(format!(
                        "{what} are of version {version}, and this program reads version \
                         {GRANTS_VERSION}: a later program wrote them"
                    )));
                }
                _ => return Err(invalid(format!("{what}: `version` is not a version"))),
            }
        }
        if name != "grant" {
            return Err(invalid(format!("{what}: a node `{name}` is not a grant")));
        }
        let mut fields = Vec::with_capacity(names.len() + 1);
        fields.push(match node.arguments().next().map(|entry| entry.value()) {
            Some(uwui_kdl::Value::String(text)) => text.text().into_owned(),
            _ => return Err(invalid(format!("{what}: a grant without its secret"))),
        });
        for property in names {
            fields.push(match node.property(property) {
                Some(uwui_kdl::Value::String(text)) => text.text().into_owned(),
                _ => return Err(invalid(format!("{what}: a grant without its {property}"))),
            });
        }
        grants.push(fields);
    }
    Ok(grants)
}

/// Writes a node `grant` of `secret` and `properties` on its own line.
fn write_grant(text: &mut String, secret: &str, properties: &[(&str, &str)]) {
    text.push_str("grant ");
    uwui_kdl::write_string(text, secret);
    for (name, value) in properties {
        // Writing to a `String` cannot fail.
        let _ = write!(text, " {name}=");
        uwui_kdl::write_string(text, value);
    }
    text.push('\n');
}

/// The hash that `text`, 64 hexadecimal digits, writes.
fn hash_of_text(text: &str) -> io::Result<[u8; 32]> {
    blake3::Hash::from_hex(text)
        .map(|hash| *hash.as_bytes())
        .map_err(|_| invalid("the program's grants hold a hash that is not one"))
}

/// Writes `text` at `path` whole or not at all: a file beside it, of mode 0600 on Unix, synced,
/// then renamed over it. Its folder is made if it is not.
fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut beside = path.as_os_str().to_owned();
    beside.push(format!(".{}.new", std::process::id()));
    let beside = PathBuf::from(beside);
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = options.open(&beside).and_then(|mut file| {
        file.write_all(text.as_bytes())?;
        file.sync_all()
    });
    let renamed = written.and_then(|()| fs::rename(&beside, path));
    if renamed.is_err() {
        let _ = fs::remove_file(&beside);
    }
    renamed
}

#[cfg(test)]
mod tests;
