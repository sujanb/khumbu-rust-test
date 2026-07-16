#[derive(Debug, Clone)]
pub struct CSVFormat {
    pub delimiter: char,
    pub quote_char: char,
}

impl Default for CSVFormat {
    fn default() -> Self {
        Self { delimiter: ',', quote_char: '"' }
    }
}
