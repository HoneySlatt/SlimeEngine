//! The clipboard's text between the program and each platform: its line breaks, its end, what is
//! no text, and the most that is read. Part of the core, tested on every platform
//! (`docs/adr/0379-the-clipboard-always-read-through-the-system-its-text-carried-within-the-loop.md`).
//!
//! A program's lines end with a line feed alone. The other programs' may end with a carriage
//! return too, which every Windows program writes, or with one alone: both are read as a line feed.
//! What this module and its callers log never holds the text.

/// The most bytes of text read from another program: a clipboard that holds more, or never ends,
/// is answered with no text rather than fill the memory.
pub(crate) const MOST_READ: usize = 16 << 20;

/// The text of another program's `bytes`, in UTF-8: what is not is replaced, as a browser does; a
/// null that ends it, which some programs count in, is not of it. None for no text: a program that
/// gives nothing has not answered, and pasting an empty text would delete what is selected.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "only Linux's displays give the text in bytes")
)]
pub(crate) fn text_of(mut bytes: Vec<u8>) -> Option<String> {
    while bytes.last() == Some(&0) {
        bytes.pop();
    }
    let text = String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned());
    given(text)
}

/// The text of `bytes` in Latin-1, X11's `STRING`, as [`text_of`] reads UTF-8.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "only X11's programs give Latin-1")
)]
pub(crate) fn text_of_latin1(bytes: &[u8]) -> Option<String> {
    let text: String = bytes.iter().map(|&byte| char::from(byte)).collect();
    given(text.trim_end_matches('\0').to_owned())
}

/// `text` in Latin-1, X11's `STRING`: a character that it has not is a question mark there.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "only X11's programs ask Latin-1")
)]
pub(crate) fn latin1_of(text: &str) -> Vec<u8> {
    text.chars()
        .map(|each| u8::try_from(u32::from(each)).unwrap_or(b'?'))
        .collect()
}

/// The text of Windows' `units`, in UTF-16, as [`text_of`] reads bytes: it ends at its first null,
/// as Windows says, the memory that holds it being larger.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows gives units"))]
pub(crate) fn text_of_wide(units: &[u16]) -> Option<String> {
    let end = units.iter().position(|&unit| unit == 0);
    given(String::from_utf16_lossy(
        &units[..end.unwrap_or(units.len())],
    ))
}

/// `text` in Windows' units: each line ended by a carriage return and a line feed, which its oldest
/// programs need, and the null that ends it. A null within the text would end it there, the rest
/// lost: it is left out.
#[cfg_attr(not(windows), allow(dead_code, reason = "only Windows takes units"))]
pub(crate) fn wide_of(text: &str) -> Vec<u16> {
    let mut units = Vec::with_capacity(text.len() + 1);
    let mut before = 0;
    for unit in text.encode_utf16().filter(|&unit| unit != 0) {
        if unit == u16::from(b'\n') && before != u16::from(b'\r') {
            units.push(u16::from(b'\r'));
        }
        units.push(unit);
        before = unit;
    }
    units.push(0);
    units
}

/// `text` as the program is given it: its lines ended by a line feed alone; none where it is empty.
fn given(text: String) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    if text.contains('\r') {
        return Some(text.replace("\r\n", "\n").replace('\r', "\n"));
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_read_whole_its_lines_ended_by_a_line_feed() {
        let read = |bytes: &[u8]| text_of(bytes.to_vec());
        assert_eq!(read("où ça\n".as_bytes()).as_deref(), Some("où ça\n"));
        assert_eq!(read(b"a\r\nb\rc\nd").as_deref(), Some("a\nb\nc\nd"));
        assert_eq!(read(b"a\r\r\n").as_deref(), Some("a\n\n"));
        assert_eq!(read(b"counted\0").as_deref(), Some("counted"));
        assert_eq!(read(b"cut \xe2\x82").as_deref(), Some("cut \u{fffd}"));
    }

    #[test]
    fn nothing_given_is_no_text() {
        assert_eq!(text_of(Vec::new()), None);
        assert_eq!(text_of(vec![0]), None);
        assert_eq!(text_of_wide(&[]), None);
        assert_eq!(text_of_wide(&[0, 65]), None);
    }

    #[test]
    fn latin1_gives_and_takes_the_characters_that_it_has() {
        assert_eq!(latin1_of("où €"), b"o\xf9 ?");
        assert_eq!(text_of_latin1(b"o\xf9\r\n\0").as_deref(), Some("où\n"));
        assert_eq!(text_of_latin1(b"\0"), None);
    }

    #[test]
    fn windows_text_ends_at_its_null_and_its_lines_as_its_programs_write_them() {
        let units = |text: &str| text.encode_utf16().collect::<Vec<_>>();
        assert_eq!(wide_of("a\nb\r\nc"), units("a\r\nb\r\nc\0"));
        assert_eq!(wide_of("a\0b"), units("ab\0"));
        assert_eq!(wide_of(""), [0]);
        assert_eq!(text_of_wide(&wide_of("é\n🦎")).as_deref(), Some("é\n🦎"));
        // Memory larger than its text, and a half of a pair.
        assert_eq!(text_of_wide(&units("a\0trash")).as_deref(), Some("a"));
        assert_eq!(text_of_wide(&[65, 0xd800]).as_deref(), Some("A\u{fffd}"));
    }
}
