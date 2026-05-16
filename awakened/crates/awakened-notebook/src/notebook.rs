use super::cell::Cell;
use super::error::NotebookError;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notebook {
    #[serde(default)]
    pub cells: Vec<Cell>,
    #[serde(default)]
    pub metadata: serde_json::Value,
    #[serde(default = "default_nbformat_version")]
    pub nbformat_version: String,
}

fn default_nbformat_version() -> String {
    "4.5".to_string()
}

#[derive(Debug, Serialize, Deserialize)]
struct NbFormat {
    #[serde(rename = "nbformat")]
    nbformat: i32,
    #[serde(rename = "nbformat_minor")]
    nbformat_minor: i32,
    #[serde(rename = "cells")]
    cells: Option<Vec<Cell>>,
    #[serde(rename = "metadata")]
    metadata: Option<serde_json::Value>,
}

impl Notebook {
    pub fn read(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if !path.exists() {
            return Err(NotebookError::FileNotFound(path.display().to_string()).into());
        }
        let content = std::fs::read_to_string(path).context("Failed to read notebook file")?;
        Self::parse(&content)
    }

    pub fn parse(content: &str) -> Result<Self> {
        let parsed: NbFormat =
            serde_json::from_str(content).map_err(|e| NotebookError::ParseError(e.to_string()))?;

        let cells = parsed.cells.unwrap_or_default();
        let metadata = parsed.metadata.unwrap_or_default();
        let nbformat_version = format!("{}.{}", parsed.nbformat, parsed.nbformat_minor);

        Ok(Notebook {
            cells,
            metadata,
            nbformat_version,
        })
    }

    pub fn write(&self, path: impl AsRef<Path>) -> Result<()> {
        let parts: Vec<&str> = self.nbformat_version.split('.').collect();
        let nbformat: i32 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(4);
        let nbformat_minor: i32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(5);
        let nb = NbFormat {
            nbformat,
            nbformat_minor,
            cells: if self.cells.is_empty() {
                None
            } else {
                Some(self.cells.clone())
            },
            metadata: if self.metadata.is_null() {
                None
            } else {
                Some(self.metadata.clone())
            },
        };
        let content = serde_json::to_string_pretty(&nb).context("Failed to serialize notebook")?;
        std::fs::write(path, content).context("Failed to write notebook file")?;
        Ok(())
    }

    pub fn get_cell(&self, index: usize) -> Option<&Cell> {
        self.cells.get(index)
    }

    pub fn insert_cell(&mut self, index: usize, cell: Cell) {
        if index > self.cells.len() {
            self.cells.push(cell);
        } else {
            self.cells.insert(index, cell);
        }
    }

    pub fn remove_cell(&mut self, index: usize) -> Option<Cell> {
        if index < self.cells.len() {
            Some(self.cells.remove(index))
        } else {
            None
        }
    }

    pub fn update_cell(&mut self, index: usize, cell: Cell) -> Result<()> {
        if index >= self.cells.len() {
            return Err(NotebookError::InvalidCellIndex(index).into());
        }
        self.cells[index] = cell;
        Ok(())
    }

    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }
}

#[cfg(test)]
mod tests {
    use super::super::cell::CellType;
    use super::*;
    use tempfile::NamedTempFile;

    #[test]
    fn test_read_write_roundtrip() {
        let mut notebook = Notebook {
            cells: vec![
                Cell::new_code("print('hello')".to_string()),
                Cell::new_markdown("# Title".to_string()),
            ],
            metadata: serde_json::json!({"kernelspec": {"name": "python"}}),
            nbformat_version: "4.5".to_string(),
        };

        let mut file = NamedTempFile::with_suffix(".ipynb").unwrap();
        let path = file.path().to_str().unwrap();

        notebook.write(path).unwrap();

        let loaded = Notebook::read(path).unwrap();
        assert_eq!(loaded.cell_count(), 2);
        assert_eq!(loaded.cells[0].source, "print('hello')");
    }

    #[test]
    fn test_cell_crud() {
        let mut notebook = Notebook {
            cells: vec![],
            metadata: serde_json::Value::Object(Default::default()),
            nbformat_version: "4.5".to_string(),
        };

        assert_eq!(notebook.cell_count(), 0);

        let cell1 = Cell::new_code("x = 1".to_string());
        notebook.insert_cell(0, cell1);
        assert_eq!(notebook.cell_count(), 1);

        let cell2 = Cell::new_markdown("# Comment".to_string());
        notebook.insert_cell(1, cell2);
        assert_eq!(notebook.cell_count(), 2);

        assert!(notebook.get_cell(0).is_some());
        assert!(notebook.get_cell(1).is_some());
        assert!(notebook.get_cell(2).is_none());

        let removed = notebook.remove_cell(0);
        assert!(removed.is_some());
        assert_eq!(notebook.cell_count(), 1);

        let new_cell = Cell::new_raw("raw content".to_string());
        notebook.update_cell(0, new_cell).unwrap();
        assert_eq!(notebook.get_cell(0).unwrap().cell_type, CellType::Raw);
    }

    #[test]
    fn test_invalid_update() {
        let mut notebook = Notebook {
            cells: vec![Cell::new_code("x = 1".to_string())],
            metadata: serde_json::Value::Object(Default::default()),
            nbformat_version: "4.5".to_string(),
        };

        let result = notebook.update_cell(5, Cell::new_code("".to_string()));
        assert!(result.is_err());
    }
}
