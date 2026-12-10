use super::*;

impl TextEditor {
    #[cfg(test)]
    pub(crate) fn outline_guides_all(&self) -> Vec<(f64, f64, f64)> {
        let Some(fonts) = self.doc.markdown.as_ref() else { return Vec::new() };
        self.sheet().outline_guides(0, self.doc.line_count(), fonts)
    }

    #[cfg(test)]
    pub(crate) fn paragraph_bottom(&self, line: usize) -> f64 {
        self.shift().y + self.doc.bottom(line)
    }
}
