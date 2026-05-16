use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use tower_lsp::lsp_types::{DiagnosticSeverity, PublishDiagnosticsParams};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Diagnostic {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub severity: DiagnosticSeverityKind,
    pub message: String,
    pub code: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum DiagnosticSeverityKind {
    Error = 1,
    Warning = 2,
    Information = 3,
    Hint = 4,
}

impl From<DiagnosticSeverity> for DiagnosticSeverityKind {
    fn from(sev: DiagnosticSeverity) -> Self {
        match sev {
            DiagnosticSeverity::ERROR => DiagnosticSeverityKind::Error,
            DiagnosticSeverity::WARNING => DiagnosticSeverityKind::Warning,
            DiagnosticSeverity::INFORMATION => DiagnosticSeverityKind::Information,
            DiagnosticSeverity::HINT => DiagnosticSeverityKind::Hint,
            _ => DiagnosticSeverityKind::Information,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiagnosticTracker {
    diagnostics: Arc<RwLock<HashMap<String, Vec<Diagnostic>>>>,
}

impl Default for DiagnosticTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl DiagnosticTracker {
    pub fn new() -> Self {
        Self {
            diagnostics: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn publish(&self, params: &PublishDiagnosticsParams) {
        let file = params.uri.to_string();
        let diags: Vec<Diagnostic> = params
            .diagnostics
            .iter()
            .map(|d| Diagnostic {
                file: file.clone(),
                line: d.range.start.line,
                column: d.range.start.character,
                severity: d
                    .severity
                    .map(DiagnosticSeverityKind::from)
                    .unwrap_or(DiagnosticSeverityKind::Information),
                message: d.message.clone(),
                code: d.code.as_ref().map(|c| match c {
                    tower_lsp::lsp_types::NumberOrString::Number(n) => n.to_string(),
                    tower_lsp::lsp_types::NumberOrString::String(s) => s.clone(),
                }),
            })
            .collect();

        let mut map = self.diagnostics.write().unwrap();
        if diags.is_empty() {
            map.remove(&file);
        } else {
            map.insert(file, diags);
        }
    }

    pub fn get_diagnostics(&self, file: &str) -> Vec<Diagnostic> {
        let map = self.diagnostics.read().unwrap();
        map.get(file).cloned().unwrap_or_default()
    }

    pub fn get_all_diagnostics(&self) -> HashMap<String, Vec<Diagnostic>> {
        self.diagnostics.read().unwrap().clone()
    }

    pub fn get_errors_only(&self, file: &str) -> Vec<Diagnostic> {
        self.get_diagnostics(file)
            .into_iter()
            .filter(|d| d.severity == DiagnosticSeverityKind::Error)
            .collect()
    }

    pub fn get_warnings_only(&self, file: &str) -> Vec<Diagnostic> {
        self.get_diagnostics(file)
            .into_iter()
            .filter(|d| d.severity == DiagnosticSeverityKind::Warning)
            .collect()
    }

    pub fn clear(&self) {
        self.diagnostics.write().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower_lsp::lsp_types::{Diagnostic as LspDiagnostic, NumberOrString, Range, Url};

    fn make_params(uri: &str, diagnostics: Vec<LspDiagnostic>) -> PublishDiagnosticsParams {
        PublishDiagnosticsParams {
            uri: Url::parse(uri).unwrap(),
            diagnostics,
            version: None,
        }
    }

    fn make_diag(severity: DiagnosticSeverity, message: &str) -> LspDiagnostic {
        LspDiagnostic {
            range: Range {
                start: tower_lsp::lsp_types::Position {
                    line: 10,
                    character: 5,
                },
                end: tower_lsp::lsp_types::Position {
                    line: 10,
                    character: 15,
                },
            },
            severity: Some(severity),
            code: Some(NumberOrString::String("E001".into())),
            code_description: None,
            source: Some("test".into()),
            message: message.into(),
            tags: None,
            related_information: None,
            data: None,
        }
    }

    #[test]
    fn test_publish_and_retrieve() {
        let tracker = DiagnosticTracker::new();
        let params = make_params(
            "file:///test.rs",
            vec![make_diag(DiagnosticSeverity::ERROR, "syntax error")],
        );
        tracker.publish(&params);

        let diags = tracker.get_diagnostics("file:///test.rs");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].message, "syntax error");
        assert_eq!(diags[0].severity, DiagnosticSeverityKind::Error);
        assert_eq!(diags[0].line, 10);
        assert_eq!(diags[0].column, 5);
    }

    #[test]
    fn test_errors_only() {
        let tracker = DiagnosticTracker::new();
        let params = make_params(
            "file:///test.rs",
            vec![
                make_diag(DiagnosticSeverity::ERROR, "error1"),
                make_diag(DiagnosticSeverity::WARNING, "warn1"),
                make_diag(DiagnosticSeverity::ERROR, "error2"),
            ],
        );
        tracker.publish(&params);

        let errors = tracker.get_errors_only("file:///test.rs");
        assert_eq!(errors.len(), 2);
        assert!(errors
            .iter()
            .all(|d| d.severity == DiagnosticSeverityKind::Error));
    }

    #[test]
    fn test_warnings_only() {
        let tracker = DiagnosticTracker::new();
        let params = make_params(
            "file:///test.rs",
            vec![
                make_diag(DiagnosticSeverity::ERROR, "error1"),
                make_diag(DiagnosticSeverity::WARNING, "warn1"),
                make_diag(DiagnosticSeverity::WARNING, "warn2"),
            ],
        );
        tracker.publish(&params);

        let warnings = tracker.get_warnings_only("file:///test.rs");
        assert_eq!(warnings.len(), 2);
        assert!(warnings
            .iter()
            .all(|d| d.severity == DiagnosticSeverityKind::Warning));
    }

    #[test]
    fn test_clear() {
        let tracker = DiagnosticTracker::new();
        let params = make_params(
            "file:///test.rs",
            vec![make_diag(DiagnosticSeverity::ERROR, "error")],
        );
        tracker.publish(&params);
        assert!(!tracker.get_all_diagnostics().is_empty());

        tracker.clear();
        assert!(tracker.get_all_diagnostics().is_empty());
    }

    #[test]
    fn test_empty_file_returns_empty() {
        let tracker = DiagnosticTracker::new();
        let diags = tracker.get_diagnostics("file:///nonexistent.rs");
        assert!(diags.is_empty());
    }

    #[test]
    fn test_get_all_diagnostics() {
        let tracker = DiagnosticTracker::new();
        let p1 = make_params(
            "file:///a.rs",
            vec![make_diag(DiagnosticSeverity::ERROR, "err_a")],
        );
        let p2 = make_params(
            "file:///b.rs",
            vec![make_diag(DiagnosticSeverity::WARNING, "warn_b")],
        );
        tracker.publish(&p1);
        tracker.publish(&p2);

        let all = tracker.get_all_diagnostics();
        assert_eq!(all.len(), 2);
        assert!(all.contains_key("file:///a.rs"));
        assert!(all.contains_key("file:///b.rs"));
    }

    #[test]
    fn test_publish_empty_clears_file() {
        let tracker = DiagnosticTracker::new();
        let params = make_params(
            "file:///test.rs",
            vec![make_diag(DiagnosticSeverity::ERROR, "error")],
        );
        tracker.publish(&params);
        assert_eq!(tracker.get_diagnostics("file:///test.rs").len(), 1);

        let clear_params = make_params("file:///test.rs", vec![]);
        tracker.publish(&clear_params);
        assert!(tracker.get_diagnostics("file:///test.rs").is_empty());
    }

    #[test]
    fn test_diagnostic_code_number() {
        let tracker = DiagnosticTracker::new();
        let diag = LspDiagnostic {
            range: Range {
                start: tower_lsp::lsp_types::Position {
                    line: 0,
                    character: 0,
                },
                end: tower_lsp::lsp_types::Position {
                    line: 0,
                    character: 5,
                },
            },
            severity: Some(DiagnosticSeverity::ERROR),
            code: Some(NumberOrString::Number(42)),
            code_description: None,
            source: None,
            message: "numeric code".into(),
            tags: None,
            related_information: None,
            data: None,
        };
        let params = make_params("file:///test.rs", vec![diag]);
        tracker.publish(&params);

        let diags = tracker.get_diagnostics("file:///test.rs");
        assert_eq!(diags[0].code, Some("42".to_string()));
    }
}
