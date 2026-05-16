use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, RwLock};
use tower_lsp::lsp_types::{
    CallHierarchyIncomingCall, CallHierarchyItem, CallHierarchyOutgoingCall, Location,
    LocationLink, Url,
};

use crate::error::LspError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NavLocation {
    pub uri: String,
    pub line: u32,
    pub column: u32,
}

impl NavLocation {
    pub fn from_lsp(loc: &Location) -> Self {
        Self {
            uri: loc.uri.to_string(),
            line: loc.range.start.line,
            column: loc.range.start.character,
        }
    }

    pub fn from_lsp_link(link: &LocationLink) -> Self {
        Self {
            uri: link.target_uri.to_string(),
            line: link.target_range.start.line,
            column: link.target_range.start.character,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NavCallHierarchyItem {
    pub name: String,
    pub detail: Option<String>,
    pub uri: String,
    pub line: u32,
    pub column: u32,
}

impl NavCallHierarchyItem {
    pub fn from_lsp(item: &CallHierarchyItem) -> Self {
        Self {
            name: item.name.clone(),
            detail: item.detail.clone(),
            uri: item.uri.to_string(),
            line: item.range.start.line,
            column: item.range.start.character,
        }
    }
}

#[derive(Debug, Clone)]
struct NavigationState {
    root_uri: Option<Url>,
    ready: bool,
}

#[derive(Debug, Clone)]
pub struct NavigationTool {
    state: Arc<RwLock<NavigationState>>,
}

impl NavigationTool {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(NavigationState {
                root_uri: None,
                ready: false,
            })),
        }
    }

    pub fn set_ready(&self, root_uri: Option<Url>) {
        let mut state = self.state.write().unwrap();
        state.root_uri = root_uri;
        state.ready = true;
    }

    pub fn is_ready(&self) -> bool {
        self.state.read().unwrap().ready
    }

    pub fn go_to_definition(
        &self,
        _file: &str,
        _line: u32,
        _column: u32,
    ) -> Result<Vec<NavLocation>> {
        self.ensure_ready()?;
        Ok(vec![])
    }

    pub fn find_references(
        &self,
        _file: &str,
        _line: u32,
        _column: u32,
    ) -> Result<Vec<NavLocation>> {
        self.ensure_ready()?;
        Ok(vec![])
    }

    pub fn get_call_hierarchy(
        &self,
        _file: &str,
        _line: u32,
        _column: u32,
    ) -> Result<Vec<NavCallHierarchyItem>> {
        self.ensure_ready()?;
        Ok(vec![])
    }

    pub fn get_implementations(
        &self,
        _file: &str,
        _line: u32,
        _column: u32,
    ) -> Result<Vec<NavLocation>> {
        self.ensure_ready()?;
        Ok(vec![])
    }

    pub fn get_type_definition(
        &self,
        _file: &str,
        _line: u32,
        _column: u32,
    ) -> Result<Vec<NavLocation>> {
        self.ensure_ready()?;
        Ok(vec![])
    }

    #[allow(dead_code)]
    pub(crate) fn resolve_locations(&self, locations: &Option<Vec<Location>>) -> Vec<NavLocation> {
        match locations {
            Some(locs) => locs.iter().map(NavLocation::from_lsp).collect(),
            None => vec![],
        }
    }

    #[allow(dead_code)]
    pub(crate) fn resolve_location_links(
        &self,
        links: &Option<Vec<LocationLink>>,
    ) -> Vec<NavLocation> {
        match links {
            Some(ls) => ls.iter().map(NavLocation::from_lsp_link).collect(),
            None => vec![],
        }
    }

    #[allow(dead_code)]
    pub(crate) fn resolve_call_hierarchy_incoming(
        &self,
        calls: &[CallHierarchyIncomingCall],
    ) -> Vec<NavCallHierarchyItem> {
        calls
            .iter()
            .map(|c| NavCallHierarchyItem::from_lsp(&c.from))
            .collect()
    }

    #[allow(dead_code)]
    pub(crate) fn resolve_call_hierarchy_outgoing(
        &self,
        calls: &[CallHierarchyOutgoingCall],
    ) -> Vec<NavCallHierarchyItem> {
        calls
            .iter()
            .map(|c| NavCallHierarchyItem::from_lsp(&c.to))
            .collect()
    }

    fn ensure_ready(&self) -> Result<()> {
        if !self.is_ready() {
            Err(LspError::NotInitialized.into())
        } else {
            Ok(())
        }
    }
}

impl Default for NavigationTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower_lsp::lsp_types::Position;

    #[test]
    fn test_nav_location_from_lsp() {
        let loc = Location {
            uri: Url::parse("file:///test.rs").unwrap(),
            range: tower_lsp::lsp_types::Range {
                start: Position {
                    line: 5,
                    character: 10,
                },
                end: Position {
                    line: 5,
                    character: 20,
                },
            },
        };
        let nav = NavLocation::from_lsp(&loc);
        assert_eq!(nav.uri, "file:///test.rs");
        assert_eq!(nav.line, 5);
        assert_eq!(nav.column, 10);
    }

    #[test]
    fn test_nav_location_from_lsp_link() {
        let link = LocationLink {
            origin_selection_range: None,
            target_uri: Url::parse("file:///target.rs").unwrap(),
            target_range: tower_lsp::lsp_types::Range {
                start: Position {
                    line: 3,
                    character: 7,
                },
                end: Position {
                    line: 3,
                    character: 12,
                },
            },
            target_selection_range: tower_lsp::lsp_types::Range {
                start: Position {
                    line: 3,
                    character: 7,
                },
                end: Position {
                    line: 3,
                    character: 12,
                },
            },
        };
        let nav = NavLocation::from_lsp_link(&link);
        assert_eq!(nav.uri, "file:///target.rs");
        assert_eq!(nav.line, 3);
        assert_eq!(nav.column, 7);
    }

    #[test]
    fn test_nav_call_hierarchy_item_from_lsp() {
        let item = CallHierarchyItem {
            name: "main".into(),
            kind: tower_lsp::lsp_types::SymbolKind::FUNCTION,
            tags: None,
            detail: Some("fn main()".into()),
            uri: Url::parse("file:///main.rs").unwrap(),
            range: tower_lsp::lsp_types::Range {
                start: Position {
                    line: 0,
                    character: 0,
                },
                end: Position {
                    line: 0,
                    character: 10,
                },
            },
            selection_range: tower_lsp::lsp_types::Range {
                start: Position {
                    line: 0,
                    character: 0,
                },
                end: Position {
                    line: 0,
                    character: 4,
                },
            },
            data: None,
        };
        let nav = NavCallHierarchyItem::from_lsp(&item);
        assert_eq!(nav.name, "main");
        assert_eq!(nav.detail, Some("fn main()".into()));
        assert_eq!(nav.uri, "file:///main.rs");
        assert_eq!(nav.line, 0);
        assert_eq!(nav.column, 0);
    }

    #[test]
    fn test_navigation_not_ready_returns_error() {
        let nav = NavigationTool::new();
        assert!(!nav.is_ready());
        let result = nav.go_to_definition("file:///test.rs", 0, 0);
        assert!(result.is_err());
    }

    #[test]
    fn test_navigation_ready_returns_empty() {
        let nav = NavigationTool::new();
        nav.set_ready(Some(Url::parse("file:///root").unwrap()));
        assert!(nav.is_ready());

        let result = nav.go_to_definition("file:///test.rs", 0, 0);
        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }

    #[test]
    fn test_resolve_locations_none() {
        let nav = NavigationTool::new();
        let result = nav.resolve_locations(&None);
        assert!(result.is_empty());
    }

    #[test]
    fn test_resolve_locations_some() {
        let nav = NavigationTool::new();
        let locs = vec![Location {
            uri: Url::parse("file:///a.rs").unwrap(),
            range: tower_lsp::lsp_types::Range {
                start: Position {
                    line: 1,
                    character: 2,
                },
                end: Position {
                    line: 1,
                    character: 5,
                },
            },
        }];
        let result = nav.resolve_locations(&Some(locs));
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].uri, "file:///a.rs");
        assert_eq!(result[0].line, 1);
        assert_eq!(result[0].column, 2);
    }

    #[test]
    fn test_resolve_location_links_none() {
        let nav = NavigationTool::new();
        let result = nav.resolve_location_links(&None);
        assert!(result.is_empty());
    }

    #[test]
    fn test_resolve_call_hierarchy_incoming_empty() {
        let nav = NavigationTool::new();
        let result = nav.resolve_call_hierarchy_incoming(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_resolve_call_hierarchy_outgoing_empty() {
        let nav = NavigationTool::new();
        let result = nav.resolve_call_hierarchy_outgoing(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn test_all_navigation_methods_when_not_ready() {
        let nav = NavigationTool::new();
        assert!(nav.go_to_definition("f", 0, 0).is_err());
        assert!(nav.find_references("f", 0, 0).is_err());
        assert!(nav.get_call_hierarchy("f", 0, 0).is_err());
        assert!(nav.get_implementations("f", 0, 0).is_err());
        assert!(nav.get_type_definition("f", 0, 0).is_err());
    }
}
