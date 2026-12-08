use crate::AssetImportError;

/// One piece of a shader: the text of one file and the virtual path it came from.
pub(crate) struct Chunk {
    /// The virtual path of the file the text came from.
    pub path: String,
    /// The text of this piece.
    pub text: String,
    /// The 1-based line number of the piece's first line inside its own file.
    pub first_line: usize,
}

/// Reads the text that an include name resolves to.
pub(crate) trait Reader {
    /// Reads the file that `name` names, resolved against the file `from`.
    ///
    /// # Errors
    ///
    /// Returns [`AssetImportError`] when the name is invalid, the file is missing,
    /// or the file cannot be read.
    fn read(&mut self, from: &str, name: &str) -> Result<Chunk, AssetImportError>;
}

/// Expands every include of `root` and returns the pieces in shader order.
///
/// # Errors
///
/// Returns [`AssetImportError`] when a directive is malformed, an include names a
/// file that is already being expanded, or the reader fails.
pub(crate) fn expand(
    root: Chunk,
    reader: &mut impl Reader,
) -> Result<Vec<Chunk>, AssetImportError> {
    let mut pieces = Vec::new();
    let mut open = Vec::new();
    split(root, reader, &mut open, &mut pieces)?;
    Ok(pieces)
}

fn split(
    chunk: Chunk,
    reader: &mut impl Reader,
    open: &mut Vec<String>,
    pieces: &mut Vec<Chunk>,
) -> Result<(), AssetImportError> {
    open.push(chunk.path.clone());
    let mut text = String::new();
    let mut first_line = chunk.first_line;
    for (number, line) in chunk.text.split_inclusive('\n').enumerate() {
        let Some(name) = directive(line)? else {
            text.push_str(line);
            continue;
        };
        push(pieces, &chunk.path, first_line, &mut text);
        let included = reader.read(&chunk.path, name)?;
        if open.contains(&included.path) {
            log::error!(
                "{}:{}: include cycle",
                chunk.path,
                chunk.first_line + number
            );
            return Err(AssetImportError::Unreadable);
        }
        split(included, reader, open, pieces)?;
        first_line = chunk.first_line + number + 1;
    }
    push(pieces, &chunk.path, first_line, &mut text);
    open.pop();
    Ok(())
}

fn push(pieces: &mut Vec<Chunk>, path: &str, first_line: usize, text: &mut String) {
    if text.is_empty() {
        return;
    }
    pieces.push(Chunk {
        path: path.to_owned(),
        text: std::mem::take(text),
        first_line,
    });
}

fn directive(line: &str) -> Result<Option<&str>, AssetImportError> {
    let trimmed = line.trim();
    let Some(rest) = trimmed.strip_prefix("#include") else {
        return Ok(None);
    };
    if !rest.is_empty() && !rest.starts_with([' ', '\t', '"', '<']) {
        return Ok(None);
    }
    let name = quoted(rest.trim_start()).ok_or_else(|| {
        log::error!("malformed include directive: {trimmed}");
        AssetImportError::Unreadable
    })?;
    Ok(Some(name))
}

fn quoted(argument: &str) -> Option<&str> {
    let open = argument.chars().next()?;
    let close = match open {
        '"' => '"',
        '<' => '>',
        _ => return None,
    };
    let name = argument[open.len_utf8()..].strip_suffix(close)?;
    if name.is_empty() { None } else { Some(name) }
}
