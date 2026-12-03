/// Turns byte offsets into lines and columns.
pub struct LineIndex<'a> {
    text: &'a str,
    /// Byte offset where each line starts.
    starts: Vec<u32>,
}

impl<'a> LineIndex<'a> {
    pub fn new(text: &'a str) -> LineIndex<'a> {
        let mut starts = vec![0];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                starts.push(i as u32 + 1);
            }
        }
        LineIndex { text, starts }
    }

    /// 0-based line of a byte offset.
    pub fn line(&self, offset: u32) -> usize {
        match self.starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        }
    }

    /// 0-based line and 0-based column counted in characters.
    pub fn line_col(&self, offset: u32) -> (usize, usize) {
        let line = self.line(offset);
        let start = self.starts[line] as usize;
        let col = self.text[start..offset as usize].chars().count();
        (line, col)
    }

    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// Byte range of a line, without its line break.
    pub fn line_span(&self, line: usize) -> (u32, u32) {
        let start = self.starts[line];
        let mut end = self
            .starts
            .get(line + 1)
            .map_or(self.text.len() as u32, |n| n - 1);
        if end > start && self.text.as_bytes()[end as usize - 1] == b'\r' {
            end -= 1;
        }
        (start, end)
    }

    pub fn line_text(&self, line: usize) -> &'a str {
        let (s, e) = self.line_span(line);
        &self.text[s as usize..e as usize]
    }
}
