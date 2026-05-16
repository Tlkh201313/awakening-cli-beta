use regex::Regex;
use tracing::{debug, warn};

use crate::review::{Finding, Severity};

pub struct SecurityPattern {
    pub name: &'static str,
    pub category: &'static str,
    pub pattern: Regex,
    pub severity: Severity,
    pub suggestion: &'static str,
}

pub struct SecurityScanner {
    patterns: Vec<SecurityPattern>,
}

impl SecurityScanner {
    pub fn new() -> Self {
        let patterns = vec![
            SecurityPattern {
                name: "hardcoded_api_key",
                category: "hardcoded-secret",
                pattern: Regex::new(r#"(?i)(api[_-]?key|apikey)\s*[=:]\s*["'][^"']{8,}["']"#).unwrap(),
                severity: Severity::Critical,
                suggestion: "Use environment variables or a secrets manager instead of hardcoding API keys",
            },
            SecurityPattern {
                name: "hardcoded_password",
                category: "hardcoded-secret",
                pattern: Regex::new(r#"(?i)(password|passwd|pwd)\s*[=:]\s*["'][^"']{4,}["']"#).unwrap(),
                severity: Severity::Critical,
                suggestion: "Store passwords in environment variables or a secure vault",
            },
            SecurityPattern {
                name: "hardcoded_token",
                category: "hardcoded-secret",
                pattern: Regex::new(r#"(?i)(auth[_-]?token|access[_-]?token|bearer)\s*[=:]\s*["'][a-zA-Z0-9_.-]{10,}["']"#).unwrap(),
                severity: Severity::Critical,
                suggestion: "Use environment variables or a secrets manager for tokens",
            },
            SecurityPattern {
                name: "aws_access_key",
                category: "hardcoded-secret",
                pattern: Regex::new(r#"AKIA[0-9A-Z]{16}"#).unwrap(),
                severity: Severity::Critical,
                suggestion: "Use IAM roles or environment variables for AWS credentials",
            },
            SecurityPattern {
                name: "aws_secret_key",
                category: "hardcoded-secret",
                pattern: Regex::new(r#"(?i)aws[_-]?secret[_-]?(access)?[_-]?key\s*[=:]\s*["'][a-zA-Z0-9/+=]{20,}["']"#).unwrap(),
                severity: Severity::Critical,
                suggestion: "Use IAM roles or environment variables for AWS credentials",
            },
            SecurityPattern {
                name: "sql_injection",
                category: "injection",
                pattern: Regex::new(r#"(?i)(execute|query|raw)\s*\(\s*["'].*\$\{|\+.*["']|format!\s*\(\s*["'].*SELECT|INSERT|UPDATE|DELETE"#).unwrap(),
                severity: Severity::Critical,
                suggestion: "Use parameterized queries or an ORM instead of string interpolation",
            },
            SecurityPattern {
                name: "path_traversal",
                category: "path-traversal",
                pattern: Regex::new(r#"(?i)(read|open|include|require)\s*\(.*\.\./|\.\.\\|path\.join.*\.\."#).unwrap(),
                severity: Severity::High,
                suggestion: "Validate and sanitize file paths; use allowlists for directory access",
            },
            SecurityPattern {
                name: "unsafe_eval",
                category: "code-injection",
                pattern: Regex::new(r#"(?i)\b(eval|exec|Function\s*\()\s*\("#).unwrap(),
                severity: Severity::High,
                suggestion: "Avoid eval/exec; use safe parsing or AST-based alternatives",
            },
            SecurityPattern {
                name: "insecure_crypto_md5",
                category: "insecure-crypto",
                pattern: Regex::new(r#"(?i)(md5|MD5)\s*\(|use\s+md5|Md5::new"#).unwrap(),
                severity: Severity::High,
                suggestion: "Use SHA-256 or Argon2 for hashing; MD5 is cryptographically broken",
            },
            SecurityPattern {
                name: "insecure_crypto_sha1",
                category: "insecure-crypto",
                pattern: Regex::new(r#"(?i)(sha1|SHA-?1)\s*\(|use\s+sha1|Sha1::new"#).unwrap(),
                severity: Severity::High,
                suggestion: "Use SHA-256 or Argon2 for password hashing; SHA-1 is deprecated",
            },
            SecurityPattern {
                name: "debug_endpoint",
                category: "debug-exposure",
                pattern: Regex::new(r#"(?i)(debug|dbg|trace|console\.log)\s*\(.*req|route.*debug|/debug"#).unwrap(),
                severity: Severity::Medium,
                suggestion: "Remove debug endpoints and logging from production code",
            },
            SecurityPattern {
                name: "missing_auth",
                category: "missing-auth",
                pattern: Regex::new(r#"(?i)(admin|delete|update|create|post|put|patch).*route.*\bwithout.*auth|public.*admin|no.*auth.*required"#).unwrap(),
                severity: Severity::High,
                suggestion: "Add authentication and authorization checks to sensitive endpoints",
            },
            SecurityPattern {
                name: "private_key_file",
                category: "hardcoded-secret",
                pattern: Regex::new(r#"-----BEGIN (RSA |EC |DSA )?PRIVATE KEY-----"#).unwrap(),
                severity: Severity::Critical,
                suggestion: "Never embed private keys in source code; use a secrets manager",
            },
            SecurityPattern {
                name: "generic_secret",
                category: "hardcoded-secret",
                pattern: Regex::new(r#"(?i)(secret|secret_key|app_secret)\s*[=:]\s*["'][^"']{6,}["']"#).unwrap(),
                severity: Severity::Critical,
                suggestion: "Store secrets in environment variables or a secrets manager",
            },
        ];

        Self { patterns }
    }

    pub fn scan_file(&self, path: &str, content: &str) -> Vec<Finding> {
        let mut findings = Vec::new();

        for pattern in &self.patterns {
            for mat in pattern.pattern.find_iter(content) {
                let line_number = content[..mat.start()]
                    .lines()
                    .count();

                debug!(
                    pattern = pattern.name,
                    file = path,
                    line = line_number,
                    "security pattern matched"
                );

                findings.push(
                    Finding::new(
                        pattern.severity.clone(),
                        pattern.category,
                        path,
                        format!("{}: {}", pattern.name, mat.as_str()),
                    )
                    .with_line(line_number)
                    .with_suggestion(pattern.suggestion),
                );
            }
        }

        findings
    }

    pub fn scan_diff(&self, diff_text: &str) -> Vec<Finding> {
        let mut findings = Vec::new();

        let mut current_file = String::from("diff");
        for line in diff_text.lines() {
            if line.starts_with("+++") || line.starts_with("---") {
                if line.starts_with("+++") {
                    current_file = line
                        .trim_start_matches("+++ b/")
                        .trim_start_matches("+++ a/")
                        .to_string();
                }
                continue;
            }

            if line.starts_with('+') {
                for pattern in &self.patterns {
                    if pattern.pattern.is_match(line) {
                        warn!(
                            pattern = pattern.name,
                            file = current_file,
                            "security issue in diff"
                        );

                        findings.push(
                            Finding::new(
                                pattern.severity.clone(),
                                pattern.category,
                                &current_file,
                                format!("{}: {}", pattern.name, line.trim_start_matches('+')),
                            )
                            .with_suggestion(pattern.suggestion),
                        );
                    }
                }
            }
        }

        findings
    }
}

impl Default for SecurityScanner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scanner() -> SecurityScanner {
        SecurityScanner::new()
    }

    #[test]
    fn test_detects_hardcoded_api_key() {
        let s = scanner();
        let content = r#"let api_key = "sk-1234567890abcdefghij";"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "hardcoded-secret"));
    }

    #[test]
    fn test_detects_hardcoded_password() {
        let s = scanner();
        let content = r#"password = "SuperSecret123!";"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "hardcoded-secret"));
    }

    #[test]
    fn test_detects_hardcoded_token() {
        let s = scanner();
        let content = r#"auth_token = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.test";"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "hardcoded-secret"));
    }

    #[test]
    fn test_detects_aws_access_key() {
        let s = scanner();
        let content = r#"aws_key = "AKIAIOSFODNN7EXAMPLE";"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "hardcoded-secret"));
    }

    #[test]
    fn test_detects_aws_secret_key() {
        let s = scanner();
        let content = r#"aws_secret_access_key = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "hardcoded-secret"));
    }

    #[test]
    fn test_detects_sql_injection() {
        let s = scanner();
        let content = r#"query(format!("SELECT * FROM users WHERE id = {}", user_id));"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "injection"));
    }

    #[test]
    fn test_detects_path_traversal() {
        let s = scanner();
        let content = r#"fs::read(format!("../../etc/passwd"))?;"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "path-traversal"));
    }

    #[test]
    fn test_detects_unsafe_eval() {
        let s = scanner();
        let content = r#"eval(user_input);"#;
        let findings = s.scan_file("test.js", content);
        assert!(findings.iter().any(|f| f.category == "code-injection"));
    }

    #[test]
    fn test_detects_insecure_crypto_md5() {
        let s = scanner();
        let content = r#"let hash = md5(password);"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "insecure-crypto"));
    }

    #[test]
    fn test_detects_insecure_crypto_sha1() {
        let s = scanner();
        let content = r#"let hash = sha1(data);"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "insecure-crypto"));
    }

    #[test]
    fn test_detects_debug_endpoint() {
        let s = scanner();
        let content = r#"app.get("/debug", (req) => console.log(req));"#;
        let findings = s.scan_file("test.js", content);
        assert!(findings.iter().any(|f| f.category == "debug-exposure"));
    }

    #[test]
    fn test_detects_private_key() {
        let s = scanner();
        let content = r#"-----BEGIN RSA PRIVATE KEY-----
MIIEowIBAAKCAQEA...
-----END RSA PRIVATE KEY-----"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "hardcoded-secret"));
    }

    #[test]
    fn test_detects_generic_secret() {
        let s = scanner();
        let content = r#"secret = "my_super_secret_value_123";"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().any(|f| f.category == "hardcoded-secret"));
    }

    #[test]
    fn test_scan_diff_detects_additions() {
        let s = scanner();
        let diff = r#"--- a/src/config.rs
+++ b/src/config.rs
@@ -1,3 +1,4 @@
 pub struct Config {
+    api_key = "sk-1234567890abcdefghij";
     pub host: String,
 }"#;
        let findings = s.scan_diff(diff);
        assert!(!findings.is_empty());
        assert!(findings.iter().any(|f| f.file == "src/config.rs"));
    }

    #[test]
    fn test_clean_code_no_findings() {
        let s = scanner();
        let content = r#"fn add(a: i32, b: i32) -> i32 {
    a + b
}

fn main() {
    println!("Hello, world!");
}"#;
        let findings = s.scan_file("clean.rs", content);
        assert!(findings.is_empty());
    }

    #[test]
    fn test_finding_has_line_number() {
        let s = scanner();
        let content = r#"fn setup() {
    let api_key = "sk-1234567890abcdefghij";
    println!("done");
}"#;
        let findings = s.scan_file("test.rs", content);
        let api_finding = findings.iter().find(|f| f.category == "hardcoded-secret").unwrap();
        assert_eq!(api_finding.line, Some(2));
    }

    #[test]
    fn test_finding_has_suggestion() {
        let s = scanner();
        let content = r#"password = "hunter2";"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.iter().all(|f| f.suggestion.is_some()));
    }

    #[test]
    fn test_multiple_patterns_same_file() {
        let s = scanner();
        let content = r#"api_key = "sk-1234567890abcdefghij";
password = "hunter2";
let hash = md5(data);"#;
        let findings = s.scan_file("test.rs", content);
        assert!(findings.len() >= 3);
    }
}
