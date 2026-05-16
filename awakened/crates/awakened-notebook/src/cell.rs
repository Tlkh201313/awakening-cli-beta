use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CellType {
    Code,
    Markdown,
    Raw,
}

impl CellType {
    pub fn display_name(&self) -> &'static str {
        match self {
            CellType::Code => "code",
            CellType::Markdown => "markdown",
            CellType::Raw => "raw",
        }
    }
}

impl fmt::Display for CellType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputType {
    ExecuteResult,
    DisplayData,
    Error,
    Stream,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Output {
    #[serde(rename = "output_type")]
    pub output_type: OutputType,
    pub data: serde_json::Value,
    pub metadata: serde_json::Value,
}

impl Output {
    pub fn new(output_type: OutputType, data: serde_json::Value) -> Self {
        Self {
            output_type,
            data,
            metadata: serde_json::Value::Object(Default::default()),
        }
    }

    pub fn new_error(ename: &str, evalue: &str, traceback: Vec<String>) -> Self {
        Self {
            output_type: OutputType::Error,
            data: serde_json::json!({
                "ename": ename,
                "evalue": evalue,
                "traceback": traceback,
            }),
            metadata: serde_json::Value::Object(Default::default()),
        }
    }

    pub fn new_stream(name: &str, text: &str) -> Self {
        Self {
            output_type: OutputType::Stream,
            data: serde_json::json!({
                "name": name,
                "text": text,
            }),
            metadata: serde_json::Value::Object(Default::default()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Cell {
    pub id: String,
    #[serde(rename = "cell_type")]
    pub cell_type: CellType,
    pub source: String,
    #[serde(default)]
    pub outputs: Vec<Output>,
    pub metadata: serde_json::Value,
    #[serde(rename = "execution_count")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution_count: Option<u32>,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            cell_type: CellType::Code,
            source: String::new(),
            outputs: vec![],
            metadata: serde_json::Value::Object(Default::default()),
            execution_count: None,
        }
    }
}

impl Cell {
    pub fn new(cell_type: CellType, source: String) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            cell_type,
            source,
            outputs: vec![],
            metadata: serde_json::Value::Object(Default::default()),
            execution_count: None,
        }
    }

    pub fn new_code(source: String) -> Self {
        Self::new(CellType::Code, source)
    }

    pub fn new_markdown(source: String) -> Self {
        Self::new(CellType::Markdown, source)
    }

    pub fn new_raw(source: String) -> Self {
        Self::new(CellType::Raw, source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cell_type_display() {
        assert_eq!(CellType::Code.display_name(), "code");
        assert_eq!(CellType::Markdown.display_name(), "markdown");
        assert_eq!(CellType::Raw.display_name(), "raw");
    }

    #[test]
    fn test_cell_creation() {
        let cell = Cell::new_code("print('test')".to_string());
        assert_eq!(cell.cell_type, CellType::Code);
        assert_eq!(cell.source, "print('test')");
        assert!(!cell.id.is_empty());
    }

    #[test]
    fn test_output_creation() {
        let output = Output::new_error("TypeError", "invalid type", vec![]);
        assert_eq!(output.output_type, OutputType::Error);

        let stream = Output::new_stream("stdout", "hello\n");
        assert_eq!(stream.output_type, OutputType::Stream);
    }

    #[test]
    fn test_cell_serialization() {
        let cell = Cell::new_markdown("# Hello".to_string());
        let json = serde_json::to_string(&cell).unwrap();
        assert!(json.contains("\"cell_type\":\"markdown\""));
    }
}
