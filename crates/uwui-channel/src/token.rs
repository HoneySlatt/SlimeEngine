//! The secret that a program asks of each connection from the tool that started it, and the passes
//! drawn from it.

use std::fmt;
use std::str::FromStr;

use uwui_agent::Level;

use crate::error::ChannelError;

/// The secret of a program's channel for agents: 128 bits drawn from the system's randomness by
/// whoever starts the program, given to it in its environment ([`TOKEN_ENV_VAR`](crate::TOKEN_ENV_VAR)),
/// and asked of each connection (`docs/adr/0110-how-the-editor-runs-a-games-code.md`). It is
/// written as 32 lowercase hexadecimal digits. Its `Debug` form hides it, so that a log never
/// holds it; its `Display` form is the text that the environment carries.
///
/// It lets in an agent that may ask everything. From it are drawn *passes*, secrets of the same form
/// that let in less, or say who holds them, and from which neither the token nor another pass can be
/// found: the tool that started the program gives one to whom it lets in
/// (`docs/adr/0343-m6d9a3b-cut-in-three-an-agent-looks-or-acts-the-rest-the-starting-tools-passes-drawn-from-its-token.md`).
#[derive(Clone)]
pub struct Token([u8; 16]);

/// Whom a secret that the token proves lets in ([`Token::proves`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holder {
    /// The tool that drives the program for the person, as an editor its played game.
    Person,
    /// An agent, of this level.
    Agent(Level),
}

/// Everyone that a pass lets in: one left out here has a pass that lets no one in.
const HOLDERS: [Holder; 4] = [
    Holder::Person,
    Holder::Agent(Level::Look),
    Holder::Agent(Level::Act),
    Holder::Agent(Level::Everything),
];

impl Holder {
    /// The level at which its session starts.
    pub(crate) fn level(self) -> Level {
        match self {
            Self::Person => Level::Everything,
            Self::Agent(level) => level,
        }
    }
}

impl Token {
    /// A token of 128 bits drawn from the system's randomness.
    ///
    /// # Errors
    ///
    /// [`ChannelError::Randomness`] when the system gives no random bits.
    pub fn generate() -> Result<Self, ChannelError> {
        let mut bits = [0; 16];
        getrandom::fill(&mut bits).map_err(ChannelError::Randomness)?;
        Ok(Self(bits))
    }

    /// The pass of the tool that started the program to drive it for the person, as an editor the
    /// game that it plays: the program neither names it in its mark nor logs what it does as an
    /// agent's.
    #[must_use]
    pub fn for_the_person(&self) -> Self {
        self.pass(Holder::Person)
    }

    /// The pass of an agent of `level`, which the tool that started the program gives one that it
    /// lets in.
    #[must_use]
    pub fn for_agent(&self, level: Level) -> Self {
        self.pass(Holder::Agent(level))
    }

    /// The pass of `holder`: its name's hash, keyed by the token.
    fn pass(&self, holder: Holder) -> Self {
        let name = match holder {
            Holder::Person => "uwui agents: the person's tool".to_owned(),
            Holder::Agent(level) => format!("uwui agents: {level}"),
        };
        let mut key = [0; blake3::KEY_LEN];
        key[..self.0.len()].copy_from_slice(&self.0);
        let hash = blake3::keyed_hash(&key, name.as_bytes());
        let mut bits = [0; 16];
        bits.copy_from_slice(&hash.as_bytes()[..16]);
        Self(bits)
    }

    /// Whom `text` lets in, as this token or a pass drawn from it; none for another secret. Each is
    /// compared, in a time that does not depend on where they differ.
    pub(crate) fn proves(&self, text: &str) -> Option<Holder> {
        let mut proved = self
            .matches(text)
            .then_some(Holder::Agent(Level::Everything));
        for holder in HOLDERS {
            if self.pass(holder).matches(text) {
                proved = Some(holder);
            }
        }
        proved
    }

    /// Whether `text` is this token, compared in a time that does not depend on where they
    /// differ, so that a connection cannot learn the token a digit at a time.
    pub fn matches(&self, text: &str) -> bool {
        let Ok(other) = text.parse::<Token>() else {
            return false;
        };
        self.0
            .iter()
            .zip(other.0)
            .fold(0, |differ, (a, b)| differ | (a ^ b))
            == 0
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(hidden)")
    }
}

impl FromStr for Token {
    type Err = ChannelError;

    /// The token that `text`, 32 hexadecimal digits, writes.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let malformed = || ChannelError::MalformedToken;
        if text.len() != 32 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(malformed());
        }
        let mut bits = [0; 16];
        for (byte, pair) in bits.iter_mut().zip(text.as_bytes().chunks(2)) {
            let digits = std::str::from_utf8(pair).map_err(|_| malformed())?;
            *byte = u8::from_str_radix(digits, 16).map_err(|_| malformed())?;
        }
        Ok(Self(bits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_written_as_hexadecimal_and_read_back() {
        let token = Token::generate().expect("random bits");
        let text = token.to_string();
        assert_eq!(text.len(), 32);
        assert!(token.matches(&text));
        assert!(token.matches(&text.to_uppercase()), "digits of either case");
        assert_eq!(format!("{token:?}"), "Token(hidden)");
        let other = Token::generate().expect("random bits");
        assert!(!token.matches(&other.to_string()));
        for wrong in [
            "",
            "00",
            &text[..31],
            &format!("{text}0"),
            &"g".repeat(32),
            &"+0".repeat(16),
        ] {
            assert!(!token.matches(wrong), "{wrong}");
        }
    }

    /// Each pass is a secret of its own, the same each time, that lets in whom it says; one of
    /// another token lets in no one, and a pass gives no way to another.
    #[test]
    fn a_pass_lets_in_whom_it_says_and_leads_to_no_other() {
        let token = Token::generate().expect("random bits");
        let other = Token::generate().expect("random bits");
        assert_eq!(
            token.proves(&token.to_string()),
            Some(Holder::Agent(Level::Everything))
        );
        for holder in HOLDERS {
            let pass = token.pass(holder);
            assert_eq!(token.proves(&pass.to_string()), Some(holder));
            assert!(!token.matches(&pass.to_string()), "not the token itself");
            assert_eq!(other.proves(&pass.to_string()), None);
            for wider in HOLDERS {
                assert_eq!(token.proves(&pass.pass(wider).to_string()), None);
            }
        }
        assert_eq!(token.proves(""), None);
    }
}
