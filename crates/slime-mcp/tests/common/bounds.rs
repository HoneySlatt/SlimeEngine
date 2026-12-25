//! Where an element shows, as the engine's MCP server lists it.

/// Where the element of `line`, one that `find_elements` lists, shows in its window: its left
/// column, top row, width and height.
pub fn bounds(line: &str) -> [u32; 4] {
    let at = line
        .split("; at (")
        .nth(1)
        .unwrap_or_else(|| panic!("`{line}` does not show"));
    let numbers: Vec<u32> = at
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .take(4)
        .map(|part| part.parse().expect("a number"))
        .collect();
    numbers.try_into().expect("four numbers")
}
