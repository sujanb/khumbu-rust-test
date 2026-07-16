use crate::csv_format::CSVFormat;
use crate::csv_record::CSVRecord;

pub struct CSVParser {
    format: CSVFormat,
}

impl CSVParser {
    pub fn new(format: CSVFormat) -> Self {
        Self { format }
    }

    pub fn parse(&self, input: &str) -> Vec<CSVRecord> {
        input.lines()
            .filter(|l| !l.is_empty())
            .map(|l| {
                CSVRecord::new(l.split(self.format.delimiter).map(|s| s.to_string()).collect())
            })
            .collect()
    }
}
