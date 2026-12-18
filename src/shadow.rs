//! A private git repo in .blackbox/ that snapshots the project. The real repo is never touched.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::Duration;

use anyhow::{bail, Context, Result};

const EXCLUDE: &str = ".blackbox/\nnode_modules/\ntarget/\n.env\n.env.*\n!.env.example\n";

pub struct Shadow {
    project: PathBuf,
    dir: PathBuf,
}

impl Shadow {
    pub fn open(project: &Path) -> Option<Self> {
        let dir = project.join(".blackbox/shadow.git");
        dir.join("HEAD").exists().then(|| Self { project: project.to_path_buf(), dir })
    }

    pub fn create(project: &Path) -> Result<Self> {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        if project.parent().is_none() || home.is_some_and(|h| Path::new(&h) == project) {
            bail!("run this inside a project folder, not your home or root folder");
        }

        let shadow = Self {
            project: project.to_path_buf(),
            dir: project.join(".blackbox/shadow.git"),
        };
        if !shadow.dir.join("HEAD").exists() {
            fs::create_dir_all(&shadow.dir)?;
            shadow.git(&["init", "-q"])?;
        }
        fs::create_dir_all(shadow.dir.join("info"))?;
        fs::write(shadow.dir.join("info/exclude"), EXCLUDE)?;
        shadow.snapshot()?;

        Ok(shadow)
    }

    /// Commits whatever changed and returns the current snapshot.
    pub fn snapshot(&self) -> Result<String> {
        self.clear_stale_lock();

        // parallel tool calls can fight over the index, so try a few times
        let mut tries = 0;
        loop {
            match self.commit() {
                Ok(()) => break,
                Err(err) if tries == 10 => return Err(err),
                Err(_) => thread::sleep(Duration::from_millis(100)),
            }
            tries += 1;
        }

        self.head()
    }

    pub fn head(&self) -> Result<String> {
        Ok(self.git(&["rev-parse", "HEAD"])?.trim().to_string())
    }

    fn commit(&self) -> Result<()> {
        self.git(&["add", "-A"])?;
        let clean = self.head().is_ok() && self.git(&["diff", "--cached", "--quiet"]).is_ok();
        if !clean {
            self.git(&["commit", "-q", "--no-verify", "--allow-empty", "-m", "snapshot"])?;
        }
        Ok(())
    }

    /// (status, path) pairs, where status is A, M or D.
    pub fn changed(&self, from: &str, to: &str) -> Result<Vec<(char, String)>> {
        let out = self.git(&["diff", "--name-status", "--no-renames", "-z", from, to])?;
        let mut parts = out.split('\0');
        let mut files = Vec::new();

        while let (Some(status), Some(path)) = (parts.next(), parts.next()) {
            if let Some(status) = status.chars().next() {
                files.push((status, path.to_string()));
            }
        }
        Ok(files)
    }

    /// Lines added and removed, like "+14 -3".
    pub fn stat(&self, from: &str, to: &str) -> String {
        let out = self.git(&["diff", "--shortstat", from, to]).unwrap_or_default();
        let count = |word: &str| {
            out.split(',')
                .find(|part| part.contains(word))
                .and_then(|part| part.split_whitespace().next())
                .unwrap_or("0")
                .to_string()
        };
        format!("+{} -{}", count("insertion"), count("deletion"))
    }

    pub fn diff(&self, from: &str, to: &str) -> Result<String> {
        self.git(&["diff", "--no-renames", from, to])
    }

    pub fn has(&self, commit: &str, path: &str) -> bool {
        let spec = format!("{commit}:{path}");
        self.git(&["cat-file", "-e", spec.as_str()]).is_ok()
    }

    /// Puts one file back the way it was, deleting it if it didn't exist yet.
    pub fn restore(&self, commit: &str, path: &str) -> Result<()> {
        if self.has(commit, path) {
            let spec = format!(":(literal){path}");
            self.git(&["checkout", commit, "--", spec.as_str()])?;
        } else {
            let full = self.project.join(path);
            if full.exists() {
                fs::remove_file(&full).with_context(|| format!("couldn't delete {path}"))?;
            }
        }
        Ok(())
    }

    // a hook that got killed mid-commit leaves this behind and blocks every later one
    fn clear_stale_lock(&self) {
        let lock = self.dir.join("index.lock");
        let old = fs::metadata(&lock)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age.as_secs() > 60));
        if old {
            let _ = fs::remove_file(lock);
        }
    }

    fn git(&self, args: &[&str]) -> Result<String> {
        let output: Output = Command::new("git")
            .arg("--git-dir")
            .arg(&self.dir)
            .arg("--work-tree")
            .arg(&self.project)
            .args([
                "-c", "user.name=agent-blackbox",
                "-c", "user.email=blackbox@localhost",
                "-c", "commit.gpgsign=false",
                "-c", "core.autocrlf=false",
                "-c", "core.safecrlf=false",
                "-c", "core.quotepath=false",
                // noticeably quicker `add` on big projects
                "-c", "core.untrackedCache=true",
                "-c", "feature.manyFiles=true",
            ])
            .args(args)
            .current_dir(&self.project)
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .output()
            .context("couldn't run git, is it installed?")?;

        if !output.status.success() {
            bail!("git: {}", String::from_utf8_lossy(&output.stderr).trim());
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_edits_and_removes_new_files() {
        let root = std::env::temp_dir().join(format!("blackbox-shadow-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.txt"), "one").unwrap();
        fs::write(root.join(".env"), "KEY=1").unwrap();

        let shadow = Shadow::create(&root).unwrap();
        let before = shadow.head().unwrap();
        fs::write(root.join("a.txt"), "two").unwrap();
        fs::write(root.join("new file.txt"), "x").unwrap();
        let after = shadow.snapshot().unwrap();

        let changed = shadow.changed(&before, &after).unwrap();
        assert_eq!(changed.len(), 2);
        assert!(!shadow.has(&after, ".env"));

        for (_, path) in changed {
            shadow.restore(&before, &path).unwrap();
        }
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "one");
        assert!(!root.join("new file.txt").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
