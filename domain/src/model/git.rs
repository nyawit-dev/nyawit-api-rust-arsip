//! Model Git Studio (batch 7): parsing murni keluaran git CLI
//! (`status --porcelain=v2 --branch`, `log --format=...`,
//! `branch`) agar bisa dites tanpa repo. Eksekusi perintah git
//! ada di core (`service::git`); GUI di `pkg/feature/git`.

use serde::{Deserialize, Serialize};

/// Status satu file: kode index (staged) + worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitFileStatus {
    pub path: String,
    /// Path asal untuk rename/copy.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub orig_path: String,
    /// Kode status index: `.` bersih, `M/A/D/R/C/U/?`.
    pub index: char,
    /// Kode status worktree.
    pub worktree: char,
    pub untracked: bool,
    pub conflicted: bool,
}

impl GitFileStatus {
    pub fn staged(&self) -> bool {
        !self.untracked && self.index != '.' && self.index != ' '
    }

    pub fn unstaged(&self) -> bool {
        self.untracked || (self.worktree != '.' && self.worktree != ' ')
    }

    pub fn label(&self) -> String {
        if self.conflicted {
            format!("KONFLIK {}", self.path)
        } else if self.untracked {
            format!("? {}", self.path)
        } else if self.orig_path.is_empty() {
            format!("{}{} {}", self.index, self.worktree, self.path)
        } else {
            format!(
                "{}{} {} -> {}",
                self.index, self.worktree, self.orig_path, self.path
            )
        }
    }
}

/// Status repo dari `git status --porcelain=v2 --branch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GitStatus {
    pub branch: String,
    pub upstream: String,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<GitFileStatus>,
}

impl GitStatus {
    pub fn is_clean(&self) -> bool {
        self.files.is_empty()
    }

    pub fn conflicts(&self) -> Vec<&GitFileStatus> {
        self.files.iter().filter(|file| file.conflicted).collect()
    }

    pub fn summary(&self) -> String {
        let staged = self.files.iter().filter(|file| file.staged()).count();
        let unstaged = self.files.iter().filter(|file| file.unstaged()).count();
        let conflicts = self.conflicts().len();
        format!(
            "branch {} (+{} -{}) · {} file ({} staged, {} belum, {} konflik)",
            if self.branch.is_empty() {
                "(detached)"
            } else {
                &self.branch
            },
            self.ahead,
            self.behind,
            self.files.len(),
            staged,
            unstaged,
            conflicts
        )
    }
}

/// Parse `git status --porcelain=v2 --branch`.
///
/// Baris: `# branch.head <nama>`, `# branch.upstream <nama>`,
/// `# branch.ab +<ahead> -<behind>`, `1 XY ... <path>`,
/// `2 XY ... <path>\t<orig>`, `u XY ... <path>` (konflik),
/// `? <path>` (untracked), `! <path>` (ignored, dilewati).
pub fn parse_git_status(text: &str) -> GitStatus {
    let mut status = GitStatus::default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("# branch.head ") {
            let head = rest.trim();
            status.branch = if head == "(detached from HEAD)" || head.starts_with("(detached") {
                String::new()
            } else {
                head.to_string()
            };
        } else if let Some(rest) = line.strip_prefix("# branch.upstream ") {
            status.upstream = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("# branch.ab ") {
            for part in rest.split_whitespace() {
                if let Some(ahead) = part.strip_prefix('+') {
                    status.ahead = ahead.parse().unwrap_or(0);
                } else if let Some(behind) = part.strip_prefix('-') {
                    status.behind = behind.parse().unwrap_or(0);
                }
            }
        } else if let Some(path) = line.strip_prefix("? ") {
            status.files.push(GitFileStatus {
                path: unquote_path(path.trim()),
                orig_path: String::new(),
                index: '?',
                worktree: '?',
                untracked: true,
                conflicted: false,
            });
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("u ") {
            let kind = line.as_bytes()[0] as char;
            // Field dipisah spasi; path adalah sisa sesudah field
            // metadata (8 untuk `1`, 9 untuk `2`, 10 untuk `u`).
            let fields = match kind {
                '1' => 8,
                '2' => 9,
                _ => 10,
            };
            let mut parts = line.splitn(fields + 1, ' ');
            let _kind = parts.next();
            let xy = parts.next().unwrap_or("..");
            let mut chars = xy.chars();
            let index = chars.next().unwrap_or('.');
            let worktree = chars.next().unwrap_or('.');
            let rest = parts.nth(fields - 2).unwrap_or_default();
            let (path, orig_path) = match rest.split_once('\t') {
                Some((path, orig)) => (unquote_path(path.trim()), unquote_path(orig.trim())),
                None => (unquote_path(rest.trim()), String::new()),
            };
            if path.is_empty() {
                continue;
            }
            let conflicted = kind == 'u'
                || index == 'U'
                || worktree == 'U'
                || (index == 'A' && worktree == 'A')
                || (index == 'D' && worktree == 'D');
            status.files.push(GitFileStatus {
                path,
                orig_path,
                index,
                worktree,
                untracked: false,
                conflicted,
            });
        }
        // Baris `!` (ignored) dan header lain dilewati.
    }
    status
}

fn unquote_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].replace("\\\"", "\"")
    } else {
        trimmed.to_string()
    }
}

/// Satu commit dari `git log`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitCommit {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub subject: String,
}

impl GitCommit {
    pub fn short_hash(&self) -> &str {
        &self.hash[..self.hash.len().min(8)]
    }

    pub fn label(&self) -> String {
        format!(
            "{} {} {} — {}",
            self.short_hash(),
            self.date,
            self.author,
            self.subject
        )
    }
}

/// Format log yang dipakai core: field dipisah unit-separator.
pub const GIT_LOG_FORMAT: &str = "%H%x1f%an%x1f%ad%x1f%s";

pub fn parse_git_log(text: &str) -> Vec<GitCommit> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\u{1f}');
            let hash = parts.next()?.trim().to_string();
            if hash.is_empty() {
                return None;
            }
            Some(GitCommit {
                hash,
                author: parts.next().unwrap_or_default().to_string(),
                date: parts.next().unwrap_or_default().to_string(),
                subject: parts.next().unwrap_or_default().to_string(),
            })
        })
        .collect()
}

/// Satu branch dari `git branch --format=%(refname:short)%09%(HEAD)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitBranch {
    pub name: String,
    pub current: bool,
}

pub fn parse_git_branches(text: &str) -> Vec<GitBranch> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_end();
            if line.trim().is_empty() {
                return None;
            }
            // Format tab kita, atau keluaran `git branch` biasa
            // (`* nama` / `  nama`).
            if let Some((name, head)) = line.split_once('\t') {
                let name = name.trim().to_string();
                if name.is_empty() {
                    return None;
                }
                return Some(GitBranch {
                    name,
                    current: head.trim() == "*",
                });
            }
            let current = line.starts_with('*');
            let name = line.trim_start_matches(['*', ' ']).trim().to_string();
            if name.is_empty() || name.starts_with('(') {
                return None;
            }
            Some(GitBranch { name, current })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_status_porcelain_v2() {
        let text = "\
# branch.oid abc123
# branch.head fitur/git
# branch.upstream origin/fitur/git
# branch.ab +2 -1
1 M. N... 100644 100644 100644 abc abc src/staged.rs
1 .M N... 100644 100644 100644 abc abc src/ubah.rs
2 R. N... 100644 100644 100644 abc abc R100 src/baru.rs\tsrc/lama.rs
u UU N... 100644 100644 100644 100644 a b c konflik.yaml
? catatan.txt
! target/
";
        let status = parse_git_status(text);
        assert_eq!(status.branch, "fitur/git");
        assert_eq!(status.upstream, "origin/fitur/git");
        assert_eq!((status.ahead, status.behind), (2, 1));
        assert_eq!(status.files.len(), 5);
        assert!(status.files[0].staged() && !status.files[0].unstaged());
        assert!(status.files[1].unstaged());
        assert_eq!(status.files[2].orig_path, "src/lama.rs");
        assert_eq!(status.files[2].path, "src/baru.rs");
        assert_eq!(status.conflicts().len(), 1);
        assert!(status.files[4].untracked);
        assert!(!status.is_clean());
        assert!(status.summary().contains("1 konflik"));
        assert!(parse_git_status("# branch.head main\n").is_clean());
    }

    #[test]
    fn parse_log_dan_branch() {
        let log = "abc123def456\u{1f}Ringga\u{1f}2026-12-14\u{1f}feat: git studio\n";
        let commits = parse_git_log(log);
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].short_hash(), "abc123de");
        assert!(commits[0].label().contains("feat: git studio"));

        let branches = parse_git_branches("main\t*\nfitur\t\n");
        assert_eq!(branches.len(), 2);
        assert!(branches[0].current);
        let plain = parse_git_branches("* main\n  dev\n");
        assert!(plain[0].current && !plain[1].current);
    }
}
