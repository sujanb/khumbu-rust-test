#[derive(Debug, Clone, PartialEq)]
pub struct CSVRecord {
    values: Vec<String>,
}

impl CSVRecord {
    pub fn new(values: Vec<String>) -> Self {
        Self { values }
    }

    pub fn get(&self, i: usize) -> Option<&str> {
        self.values.get(i).map(|s| s.as_str())
    }

    pub fn size(&self) -> usize {
        self.values.len()
    }
}
