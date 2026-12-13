//! Git Studio dasar (batch 7) lewat git CLI sistem: status,
//! stage/unstage, commit, branch list/switch/create, pull/push,
//! stash, log, diff, daftar konflik, clone/init.
//!
//! Batas jujur: butuh `git` terpasang; tidak ada merge/rebase
//! interaktif, tidak ada penampil konflik 3-arah (daftar file
//! konflik + diff saja, selesaikan di editor lalu stage).
//! Token push/pull dibaca dari env `NYAWIT_GIT_TOKEN` (atau
//! `GIT_TOKEN`) dan diteruskan lewat credential helper yang
//! membaca env — token tidak masuk argv proses maupun log.

use std::path::{Path, PathBuf};
use std::process::Command;

use domain::git::{
    parse_git_branches, parse_git_log, parse_git_status, GitBranch, GitCommit, GitStatus,
    GIT_LOG_FORMAT,
};

/// Repo git pada satu folder kerja.
#[derive(Debug, Clone)]
pub struct GitRepo {
    dir: PathBuf,
}

impl GitRepo {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Apakah git CLI tersedia di PATH.
    pub fn git_available() -> bool {
        Command::new("git")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        self.run_env(args, false)
    }

    fn run_env(&self, args: &[&str], with_token: bool) -> Result<String, String> {
        let mut command = Command::new("git");
        command.arg("-C").arg(&self.dir);
        if with_token
            && (std::env::var_os("NYAWIT_GIT_TOKEN").is_some()
                || std::env::var_os("GIT_TOKEN").is_some())
        {
            // Helper membaca token dari env saat git meminta
            // kredensial; token tidak pernah jadi argumen.
            command.args([
                "-c",
                "credential.helper=!f() { echo username=x-access-token; \
                 echo \"password=${NYAWIT_GIT_TOKEN:-$GIT_TOKEN}\"; }; f",
            ]);
        }
        let output = command
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|error| format!("git tidak bisa dijalankan: {error}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            Ok(stdout)
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let message = stderr.trim();
            Err(if message.is_empty() {
                format!("git {} gagal ({})", args.join(" "), output.status)
            } else {
                message.to_string()
            })
        }
    }

    pub fn is_repo(&self) -> bool {
        self.run(&["rev-parse", "--git-dir"]).is_ok()
    }

    pub fn init(&self) -> Result<String, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        self.run(&["init"])
    }

    /// Clone `url` ke folder repo ini (folder dibuat git).
    pub fn clone(url: &str, dir: &Path) -> Result<String, String> {
        let parent = dir.parent().unwrap_or_else(|| Path::new("."));
        let name = dir
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("folder tujuan clone tidak valid")?;
        GitRepo::new(parent).run_env(&["clone", url, name], true)
    }

    pub fn status(&self) -> Result<GitStatus, String> {
        Ok(parse_git_status(&self.run(&[
            "status",
            "--porcelain=v2",
            "--branch",
        ])?))
    }

    /// Stage file tertentu; kosong = semua perubahan.
    pub fn stage(&self, paths: &[String]) -> Result<String, String> {
        if paths.is_empty() {
            self.run(&["add", "-A"])
        } else {
            let mut args = vec!["add", "--"];
            args.extend(paths.iter().map(String::as_str));
            self.run(&args)
        }
    }

    pub fn unstage(&self, paths: &[String]) -> Result<String, String> {
        if paths.is_empty() {
            self.run(&["reset", "-q"])
        } else {
            let mut args = vec!["reset", "-q", "--"];
            args.extend(paths.iter().map(String::as_str));
            self.run(&args)
        }
    }

    pub fn commit(&self, message: &str) -> Result<String, String> {
        if message.trim().is_empty() {
            return Err("pesan commit kosong".to_string());
        }
        self.run(&["commit", "-m", message.trim()])
    }

    pub fn branches(&self) -> Result<Vec<GitBranch>, String> {
        Ok(parse_git_branches(
            &self.run(&["branch", "--format=%(refname:short)%09%(HEAD)"])?,
        ))
    }

    pub fn switch_branch(&self, name: &str) -> Result<String, String> {
        self.run(&["switch", name.trim()])
    }

    pub fn create_branch(&self, name: &str) -> Result<String, String> {
        if name.trim().is_empty() {
            return Err("nama branch kosong".to_string());
        }
        self.run(&["switch", "-c", name.trim()])
    }

    pub fn pull(&self) -> Result<String, String> {
        self.run_env(&["pull", "--ff-only"], true)
    }

    pub fn push(&self) -> Result<String, String> {
        self.run_env(&["push"], true)
    }

    pub fn stash(&self, message: &str) -> Result<String, String> {
        if message.trim().is_empty() {
            self.run(&["stash", "push", "--include-untracked"])
        } else {
            self.run(&["stash", "push", "--include-untracked", "-m", message.trim()])
        }
    }

    pub fn stash_pop(&self) -> Result<String, String> {
        self.run(&["stash", "pop"])
    }

    pub fn stash_list(&self) -> Result<String, String> {
        self.run(&["stash", "list"])
    }

    pub fn log(&self, limit: usize) -> Result<Vec<GitCommit>, String> {
        let format = format!("--format={GIT_LOG_FORMAT}");
        let limit = format!("-{}", limit.clamp(1, 500));
        Ok(parse_git_log(&self.run(&[
            "log",
            &limit,
            "--date=short",
            &format,
        ])?))
    }

    /// Diff worktree (atau staged) untuk satu path / semua.
    pub fn diff(&self, path: Option<&str>, staged: bool) -> Result<String, String> {
        let mut args = vec!["diff"];
        if staged {
            args.push("--cached");
        }
        if let Some(path) = path.filter(|path| !path.trim().is_empty()) {
            args.push("--");
            args.push(path.trim());
        }
        self.run(&args)
    }

    /// Path file yang konflik (merge/rebase belum selesai).
    pub fn conflicts(&self) -> Result<Vec<String>, String> {
        Ok(self
            .status()?
            .conflicts()
            .into_iter()
            .map(|file| file.path.clone())
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_repo(tag: &str) -> Option<(GitRepo, PathBuf)> {
        if !GitRepo::git_available() {
            return None;
        }
        let dir = std::env::temp_dir().join(format!("nyawit-git-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder repo");
        let repo = GitRepo::new(dir.clone());
        repo.init().expect("git init");
        repo.run(&["config", "user.email", "tes@nyawit.id"])
            .expect("config email");
        repo.run(&["config", "user.name", "Tes Nyawit"])
            .expect("config nama");
        Some((repo, dir))
    }

    #[test]
    fn alur_git_dasar_di_repo_sementara() {
        let Some((repo, dir)) = temp_repo("dasar") else {
            return; // git tidak ada di mesin ini: lewati dengan jujur
        };
        std::fs::write(dir.join("collection.yaml"), "nama: awal\n").expect("tulis");
        let status = repo.status().expect("status");
        assert_eq!(status.files.len(), 1);
        assert!(status.files[0].untracked);

        repo.stage(&[]).expect("stage semua");
        assert!(repo.status().expect("status").files[0].staged());
        repo.commit("commit awal").expect("commit");
        assert!(repo.status().expect("status bersih").is_clean());

        std::fs::write(dir.join("collection.yaml"), "nama: ubah\n").expect("ubah");
        let diff = repo.diff(None, false).expect("diff");
        assert!(diff.contains("nama: ubah"), "{diff}");
        repo.stash("simpan dulu").expect("stash");
        assert!(repo.status().expect("bersih sesudah stash").is_clean());
        assert!(repo.stash_list().expect("list").contains("simpan dulu"));
        repo.stash_pop().expect("stash pop");
        assert!(!repo.status().expect("kotor lagi").is_clean());

        repo.stage(&["collection.yaml".to_string()]).expect("stage");
        repo.commit("ubah nama").expect("commit kedua");
        let log = repo.log(10).expect("log");
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].subject, "ubah nama");

        repo.create_branch("fitur/uji").expect("branch baru");
        assert!(repo
            .branches()
            .expect("branches")
            .iter()
            .any(|branch| branch.name == "fitur/uji" && branch.current));
        let main = repo
            .branches()
            .expect("branches")
            .into_iter()
            .find(|branch| !branch.current)
            .expect("branch utama");
        repo.switch_branch(&main.name).expect("switch kembali");
        assert_eq!(repo.conflicts().expect("konflik").len(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
