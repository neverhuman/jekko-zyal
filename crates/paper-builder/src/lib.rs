//! Canonical request, artifact, and review contract for ZYAL paper-builder v1.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

/// Default global ZYAL ref exported by the canonical workflow asset.
pub const GLOBAL_REF: &str = "zyal://global/paper-builder@1";

/// A request to build an arXiv-ready paper artifact bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperBuildRequest {
    #[serde(default)]
    pub mode: PaperBuildMode,
    #[serde(default)]
    pub journal_target: JournalTarget,
    #[serde(default, alias = "goal")]
    pub paper_goal: String,
    #[serde(default)]
    pub data_artifacts: Vec<String>,
    #[serde(default)]
    pub success_criteria: Vec<String>,
    #[serde(default)]
    pub authors: Vec<Author>,
    #[serde(default = "default_output_dir")]
    pub output_dir: String,
}

impl PaperBuildRequest {
    /// Validate the intake contract before any child workflow starts.
    pub fn validate(&self) -> Result<(), PaperBuildError> {
        if self.paper_goal.trim().is_empty() {
            return Err(PaperBuildError::InvalidRequest("paper_goal is required"));
        }
        if self.data_artifacts.is_empty() {
            return Err(PaperBuildError::InvalidRequest(
                "data_artifacts is required",
            ));
        }
        if self.success_criteria.is_empty() {
            return Err(PaperBuildError::InvalidRequest(
                "success_criteria is required",
            ));
        }
        if self.authors.is_empty() {
            return Err(PaperBuildError::InvalidRequest(
                "at least one author is required",
            ));
        }
        for author in &self.authors {
            author.validate()?;
        }
        if self.output_dir.trim().is_empty()
            || self.output_dir.starts_with('/')
            || self.output_dir.contains("..")
        {
            return Err(PaperBuildError::InvalidRequest(
                "output_dir must be a non-empty relative path without traversal",
            ));
        }
        Ok(())
    }

    pub fn review_config(&self) -> PaperReviewConfig {
        self.mode.review_config()
    }
}

impl Default for PaperBuildRequest {
    fn default() -> Self {
        Self {
            mode: PaperBuildMode::default(),
            journal_target: JournalTarget::default(),
            paper_goal: String::new(),
            data_artifacts: Vec::new(),
            success_criteria: Vec::new(),
            authors: Vec::new(),
            output_dir: default_output_dir(),
        }
    }
}

fn default_output_dir() -> String {
    "target/zyal/papers/${run_id}".to_string()
}

/// Execution depth for the paper-builder workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperBuildMode {
    /// Research, drafting, local LaTeX verify, no Jailgun review.
    Light,
    /// Light plus one final Jailgun review epoch with three reviewers.
    Medium,
    /// Medium plus five total review epochs, each with three reviewers.
    Heavy,
}

impl PaperBuildMode {
    pub fn review_config(self) -> PaperReviewConfig {
        match self {
            PaperBuildMode::Light => PaperReviewConfig {
                jailgun_epochs: 0,
                reviewers_per_epoch: 0,
            },
            PaperBuildMode::Medium => PaperReviewConfig {
                jailgun_epochs: 1,
                reviewers_per_epoch: 3,
            },
            PaperBuildMode::Heavy => PaperReviewConfig {
                jailgun_epochs: 5,
                reviewers_per_epoch: 3,
            },
        }
    }

    pub fn default_budget_usd(self) -> f64 {
        match self {
            PaperBuildMode::Light => 1.00,
            PaperBuildMode::Medium => 3.00,
            PaperBuildMode::Heavy => 9.00,
        }
    }
}

impl Default for PaperBuildMode {
    fn default() -> Self {
        Self::Light
    }
}

/// Supported journal template target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalTarget {
    Ieee,
}

impl Default for JournalTarget {
    fn default() -> Self {
        Self::Ieee
    }
}

impl fmt::Display for JournalTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JournalTarget::Ieee => write!(f, "ieee"),
        }
    }
}

/// One paper author.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub name: String,
    pub affiliation: String,
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orcid: Option<String>,
}

impl Author {
    fn validate(&self) -> Result<(), PaperBuildError> {
        if self.name.trim().is_empty() {
            return Err(PaperBuildError::InvalidRequest("author.name is required"));
        }
        if self.affiliation.trim().is_empty() {
            return Err(PaperBuildError::InvalidRequest(
                "author.affiliation is required",
            ));
        }
        if self.email.trim().is_empty() || !self.email.contains('@') {
            return Err(PaperBuildError::InvalidRequest(
                "author.email must be valid",
            ));
        }
        Ok(())
    }
}

/// Required artifact surface for a completed paper build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperArtifactContract {
    pub required_files: Vec<String>,
    pub required_globs: Vec<String>,
}

impl Default for PaperArtifactContract {
    fn default() -> Self {
        Self {
            required_files: vec![
                "main.tex".to_string(),
                "references.bib".to_string(),
                "paper.pdf".to_string(),
                "arxiv.tar.gz".to_string(),
                "build_receipt.json".to_string(),
                "ledgers/research.jsonl".to_string(),
                "ledgers/review.jsonl".to_string(),
            ],
            required_globs: vec![
                "sections/*.tex".to_string(),
                "figures/*.eps".to_string(),
                "tables/*.tex".to_string(),
            ],
        }
    }
}

impl PaperArtifactContract {
    pub fn validate_paths<I, S>(&self, paths: I) -> Result<(), PaperBuildError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let paths: BTreeSet<String> = paths.into_iter().map(|p| p.as_ref().to_string()).collect();
        for required in &self.required_files {
            if !paths.contains(required) {
                return Err(PaperBuildError::MissingArtifact(required.clone()));
            }
        }
        for glob in &self.required_globs {
            if !glob_is_satisfied(glob, &paths) {
                return Err(PaperBuildError::MissingArtifact(glob.clone()));
            }
        }
        Ok(())
    }

    pub fn arxiv_manifest(&self) -> Vec<String> {
        vec![
            "main.tex".to_string(),
            "sections/introduction.tex".to_string(),
            "sections/problem.tex".to_string(),
            "sections/methodology.tex".to_string(),
            "sections/results.tex".to_string(),
            "sections/conclusion.tex".to_string(),
            "sections/appendix.tex".to_string(),
            "references.bib".to_string(),
            "figures/draft-figure.eps".to_string(),
            "tables/results.tex".to_string(),
            "latexmkrc".to_string(),
        ]
    }
}

fn glob_is_satisfied(glob: &str, paths: &BTreeSet<String>) -> bool {
    let Some((prefix, suffix)) = glob.split_once('*') else {
        return paths.contains(glob);
    };
    paths
        .iter()
        .any(|path| path.starts_with(prefix) && path.ends_with(suffix))
}

/// Jailgun review expansion derived from [`PaperBuildMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperReviewConfig {
    pub jailgun_epochs: u8,
    pub reviewers_per_epoch: u8,
}

/// Secret-free receipt for a paper build.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaperBuildReceipt {
    pub workflow_ref: String,
    pub request_hash: String,
    pub mode: PaperBuildMode,
    pub journal_target: JournalTarget,
    pub review_config: PaperReviewConfig,
    pub artifacts: BTreeMap<String, String>,
    pub latex_verified: bool,
    pub arxiv_tar: String,
    pub research_ledger: String,
    pub review_ledger: String,
}

/// A review archive entry descriptor used by the Jailgun staging guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewArchiveEntry {
    pub path: String,
    pub size: u64,
    pub is_symlink: bool,
}

/// Validate reviewer-returned archive entries before staging.
pub fn validate_review_archive_entries(
    entries: &[ReviewArchiveEntry],
    allowed_roots: &[&str],
) -> Result<(), PaperBuildError> {
    if entries.is_empty() {
        return Err(PaperBuildError::UnsafeArchive("empty archive"));
    }
    let mut seen = BTreeSet::new();
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry.path.trim();
        if !safe_archive_path(path) {
            return Err(PaperBuildError::UnsafeArchive("path traversal"));
        }
        if entry.is_symlink {
            return Err(PaperBuildError::UnsafeArchive("symlink entry"));
        }
        if entry.size == 0 {
            return Err(PaperBuildError::UnsafeArchive("empty file"));
        }
        if !seen.insert(path.to_string()) {
            return Err(PaperBuildError::UnsafeArchive("duplicate entry"));
        }
        paths.push(path.to_string());
    }
    if looks_like_project_root_wrapper(&paths, allowed_roots) {
        return Err(PaperBuildError::UnsafeArchive("project-root wrapper"));
    }
    for path in &paths {
        if !archive_path_allowed(path, allowed_roots) {
            return Err(PaperBuildError::UnsafeArchive("out-of-scope path"));
        }
    }
    Ok(())
}

fn safe_archive_path(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.ends_with('/') || path.contains('\\') {
        return false;
    }
    path.split('/')
        .all(|component| !component.is_empty() && component != "." && component != "..")
}

fn archive_path_allowed(path: &str, allowed_roots: &[&str]) -> bool {
    allowed_roots.iter().any(|root| {
        let root = root.trim();
        if root.is_empty() {
            false
        } else if root.ends_with('/') {
            path.starts_with(root) && path.len() > root.len()
        } else {
            path == root
        }
    })
}

fn looks_like_project_root_wrapper(paths: &[String], allowed_roots: &[&str]) -> bool {
    if paths.len() < 2 {
        return false;
    }
    let mut wrapper = None;
    let mut stripped = Vec::new();
    for path in paths {
        let Some((top, rest)) = path.split_once('/') else {
            return false;
        };
        match wrapper {
            Some(existing) if existing != top => return false,
            Some(_) => {}
            None => wrapper = Some(top),
        }
        stripped.push(rest);
    }
    stripped
        .iter()
        .all(|path| archive_path_allowed(path, allowed_roots))
}

/// Format an IEEE author block.
pub fn format_ieee_authors(authors: &[Author]) -> String {
    authors
        .iter()
        .map(|author| {
            let mut lines = vec![
                format!("\\IEEEauthorblockN{{{}}}", tex_escape(&author.name)),
                format!("\\IEEEauthorblockA{{{}", tex_escape(&author.affiliation)),
                tex_escape(&author.email),
            ];
            if let Some(orcid) = &author.orcid {
                lines.push(format!("ORCID: {}", tex_escape(orcid)));
            }
            lines.push("}".to_string());
            lines.join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\\and\n")
}

/// Render the deterministic IEEE skeleton files.
pub fn render_ieee_skeleton(
    request: &PaperBuildRequest,
) -> Result<BTreeMap<String, String>, PaperBuildError> {
    request.validate()?;
    let mut files = BTreeMap::new();
    files.insert(
        "main.tex".to_string(),
        include_str!("../templates/ieee/main.tex")
            .replace("{{TITLE}}", "Research Paper Draft")
            .replace("{{AUTHORS}}", &format_ieee_authors(&request.authors))
            .replace("{{GOAL}}", &tex_escape(&request.paper_goal)),
    );
    for section in [
        "introduction",
        "problem",
        "methodology",
        "results",
        "conclusion",
        "appendix",
    ] {
        files.insert(
            format!("sections/{section}.tex"),
            render_section(section, &request.paper_goal),
        );
    }
    files.insert(
        "references.bib".to_string(),
        include_str!("../templates/ieee/references.bib").to_string(),
    );
    files.insert(
        "latexmkrc".to_string(),
        include_str!("../templates/ieee/latexmkrc").to_string(),
    );
    files.insert(
        "figures/draft-figure.eps".to_string(),
        include_str!("../templates/ieee/figures/draft-figure.eps").to_string(),
    );
    files.insert(
        "tables/results.tex".to_string(),
        include_str!("../templates/ieee/tables/results.tex").to_string(),
    );
    Ok(files)
}

fn render_section(section: &str, goal: &str) -> String {
    format!(
        "\\section{{{}}}\nThis section is reserved for verified context supporting: {}.\n",
        title_case(section),
        tex_escape(goal)
    )
}

fn title_case(s: &str) -> String {
    s.split('_')
        .flat_map(|part| part.split('-'))
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn tex_escape(s: &str) -> String {
    s.chars()
        .flat_map(|ch| match ch {
            '&' => "\\&".chars().collect::<Vec<_>>(),
            '%' => "\\%".chars().collect::<Vec<_>>(),
            '$' => "\\$".chars().collect::<Vec<_>>(),
            '#' => "\\#".chars().collect::<Vec<_>>(),
            '_' => "\\_".chars().collect::<Vec<_>>(),
            '{' => "\\{".chars().collect::<Vec<_>>(),
            '}' => "\\}".chars().collect::<Vec<_>>(),
            '~' => "\\textasciitilde{}".chars().collect::<Vec<_>>(),
            '^' => "\\textasciicircum{}".chars().collect::<Vec<_>>(),
            '\\' => "\\textbackslash{}".chars().collect::<Vec<_>>(),
            other => vec![other],
        })
        .collect()
}

/// Paper-builder contract errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaperBuildError {
    InvalidRequest(&'static str),
    MissingArtifact(String),
    UnsafeArchive(&'static str),
    Serialize(String),
}

impl fmt::Display for PaperBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequest(msg) => write!(f, "invalid paper build request: {msg}"),
            Self::MissingArtifact(path) => write!(f, "missing paper artifact: {path}"),
            Self::UnsafeArchive(msg) => write!(f, "unsafe review archive: {msg}"),
            Self::Serialize(msg) => write!(f, "paper-builder serialization failed: {msg}"),
        }
    }
}

impl std::error::Error for PaperBuildError {}

/// Deterministically hash a request for receipts.
pub fn request_hash(request: &PaperBuildRequest) -> Result<String, PaperBuildError> {
    let bytes =
        serde_json::to_vec(request).map_err(|err| PaperBuildError::Serialize(err.to_string()))?;
    Ok(format!("sha256:{}", sha256_hex(&bytes)))
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(mode: PaperBuildMode) -> PaperBuildRequest {
        PaperBuildRequest {
            mode,
            journal_target: JournalTarget::Ieee,
            paper_goal: "show a reproducible compiler result".to_string(),
            data_artifacts: vec!["target/results.csv".to_string()],
            success_criteria: vec!["latex_clean".to_string()],
            authors: vec![Author {
                name: "Ada Lovelace".to_string(),
                affiliation: "Analytical Engine Lab".to_string(),
                email: "ada@example.org".to_string(),
                orcid: Some("0000-0001-0002-0003".to_string()),
            }],
            output_dir: "target/zyal/papers/${run_id}".to_string(),
        }
    }

    #[test]
    fn mode_expands_to_review_epochs() {
        assert_eq!(PaperBuildMode::Light.review_config().jailgun_epochs, 0);
        assert_eq!(PaperBuildMode::Medium.review_config().jailgun_epochs, 1);
        assert_eq!(PaperBuildMode::Heavy.review_config().jailgun_epochs, 5);
        assert_eq!(PaperBuildMode::Heavy.review_config().reviewers_per_epoch, 3);
    }

    #[test]
    fn validates_required_intake() {
        let mut req = request(PaperBuildMode::Light);
        req.paper_goal.clear();
        assert!(req.validate().is_err());
        let mut req = request(PaperBuildMode::Light);
        req.authors[0].email = "not-an-email".to_string();
        assert!(req.validate().is_err());
    }

    #[test]
    fn ieee_author_format_is_stable() {
        let authors = format_ieee_authors(&request(PaperBuildMode::Light).authors);
        assert!(authors.contains("\\IEEEauthorblockN{Ada Lovelace}"));
        assert!(authors.contains("ORCID: 0000-0001-0002-0003"));
    }

    #[test]
    fn artifact_contract_accepts_required_bundle() {
        let contract = PaperArtifactContract::default();
        contract
            .validate_paths([
                "main.tex",
                "sections/introduction.tex",
                "references.bib",
                "figures/draft-figure.eps",
                "tables/results.tex",
                "paper.pdf",
                "arxiv.tar.gz",
                "build_receipt.json",
                "ledgers/research.jsonl",
                "ledgers/review.jsonl",
            ])
            .unwrap();
    }

    #[test]
    fn arxiv_manifest_is_source_only_and_deterministic() {
        let a = PaperArtifactContract::default().arxiv_manifest();
        let b = PaperArtifactContract::default().arxiv_manifest();
        assert_eq!(a, b);
        assert!(a.contains(&"main.tex".to_string()));
        assert!(!a.contains(&"paper.pdf".to_string()));
    }

    #[test]
    fn template_rendering_is_deterministic() {
        let req = request(PaperBuildMode::Light);
        let a = render_ieee_skeleton(&req).unwrap();
        let b = render_ieee_skeleton(&req).unwrap();
        assert_eq!(a, b);
        assert!(a["main.tex"].contains("show a reproducible compiler result"));
    }

    #[test]
    fn review_archive_policy_rejects_malicious_entries() {
        let ok = [ReviewArchiveEntry {
            path: "sections/results.tex".to_string(),
            size: 10,
            is_symlink: false,
        }];
        validate_review_archive_entries(&ok, &["sections/", "figures/", "tables/"]).unwrap();

        let bad = [ReviewArchiveEntry {
            path: "../main.tex".to_string(),
            size: 10,
            is_symlink: false,
        }];
        assert!(validate_review_archive_entries(&bad, &["sections/"]).is_err());
    }

    #[test]
    fn review_archive_allows_scoped_dirs_with_exact_top_level_files() {
        let entries = [
            ReviewArchiveEntry {
                path: "main.tex".to_string(),
                size: 10,
                is_symlink: false,
            },
            ReviewArchiveEntry {
                path: "references.bib".to_string(),
                size: 10,
                is_symlink: false,
            },
            ReviewArchiveEntry {
                path: "latexmkrc".to_string(),
                size: 10,
                is_symlink: false,
            },
            ReviewArchiveEntry {
                path: "sections/results.tex".to_string(),
                size: 10,
                is_symlink: false,
            },
        ];
        validate_review_archive_entries(
            &entries,
            &[
                "main.tex",
                "references.bib",
                "latexmkrc",
                "sections/",
                "figures/",
                "tables/",
            ],
        )
        .unwrap();
    }

    #[test]
    fn review_archive_rejects_project_root_wrapper_folder() {
        let entries = [
            ReviewArchiveEntry {
                path: "paper/main.tex".to_string(),
                size: 10,
                is_symlink: false,
            },
            ReviewArchiveEntry {
                path: "paper/sections/results.tex".to_string(),
                size: 10,
                is_symlink: false,
            },
        ];
        let err = validate_review_archive_entries(
            &entries,
            &["main.tex", "references.bib", "latexmkrc", "sections/"],
        )
        .unwrap_err();
        assert_eq!(err, PaperBuildError::UnsafeArchive("project-root wrapper"));
    }
}
