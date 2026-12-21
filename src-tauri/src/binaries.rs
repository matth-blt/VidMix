use std::env;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use crate::i18n::text;
use serde::Serialize;

/// External programs VidMix drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Ffmpeg,
    Ffprobe,
    Ytdlp,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Ffmpeg, Tool::Ffprobe, Tool::Ytdlp];

    /// Executable name without platform suffix.
    pub fn stem(self) -> &'static str {
        match self {
            Tool::Ffmpeg => "ffmpeg",
            Tool::Ffprobe => "ffprobe",
            Tool::Ytdlp => "yt-dlp",
        }
    }

    /// Executable name as found on disk (`ffmpeg.exe` on Windows).
    pub fn file_name(self) -> String {
        format!("{}{}", self.stem(), env::consts::EXE_SUFFIX)
    }

    fn label(self) -> &'static str {
        match self {
            Tool::Ffmpeg => "FFmpeg",
            Tool::Ffprobe => "FFprobe",
            Tool::Ytdlp => "yt-dlp",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// A binary found on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub path: PathBuf,
    pub system: bool,
}

/// Looks for `tool` in the private directories first, then in the system search path.
///
/// # Arguments
/// * `tool` - Binary to look for.
/// * `private_dirs` - Directories managed by VidMix, in priority order.
/// * `system_dirs` - Directories of the system search path.
///
/// # Returns
/// The first match, flagged as system when it comes from `system_dirs`.
pub fn locate(tool: Tool, private_dirs: &[PathBuf], system_dirs: &[PathBuf]) -> Option<Resolved> {
    let file_name = tool.file_name();
    let find = |dirs: &[PathBuf]| {
        dirs.iter()
            .map(|dir| dir.join(&file_name))
            .find(|path| path.is_file())
    };

    find(private_dirs)
        .map(|path| Resolved {
            path,
            system: false,
        })
        .or_else(|| find(system_dirs).map(|path| Resolved { path, system: true }))
}

/// Directories of `PATH`, plus the package-manager prefixes macOS hides from apps launched by Finder.
pub fn system_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|value| env::split_paths(&value).collect())
        .unwrap_or_default();

    if cfg!(target_os = "macos") {
        for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"] {
            let extra = PathBuf::from(extra);
            if !dirs.contains(&extra) {
                dirs.push(extra);
            }
        }
    }

    dirs
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BinaryStatus {
    found: bool,
    path: Option<String>,
    is_system: bool,
}

#[derive(Serialize)]
pub struct BinariesReport {
    ffmpeg: BinaryStatus,
    ffprobe: BinaryStatus,
    ytdlp: BinaryStatus,
}

/// Binary locations shared by every command, refreshed after each install.
pub struct Binaries {
    local_dir: PathBuf,
    private_dirs: Vec<PathBuf>,
    resolved: RwLock<[Option<Resolved>; 3]>,
}

impl Binaries {
    /// # Arguments
    /// * `local_dir` - Directory where VidMix installs binaries.
    /// * `legacy_dir` - Directory used by the former Electron build, reused when present.
    pub fn new(local_dir: PathBuf, legacy_dir: Option<PathBuf>) -> Self {
        let private_dirs = std::iter::once(local_dir.clone())
            .chain(legacy_dir)
            .collect();
        let binaries = Self {
            local_dir,
            private_dirs,
            resolved: RwLock::new([None, None, None]),
        };
        binaries.refresh();
        binaries
    }

    /// Re-runs detection for every tool.
    pub fn refresh(&self) {
        let system_dirs = system_dirs();
        let resolved = Tool::ALL.map(|tool| locate(tool, &self.private_dirs, &system_dirs));
        *self
            .resolved
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = resolved;
    }

    pub fn get(&self, tool: Tool) -> Option<Resolved> {
        self.resolved
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())[tool.index()]
        .clone()
    }

    /// # Errors
    /// A user-facing message when the tool is missing.
    pub fn path(&self, tool: Tool) -> Result<PathBuf, String> {
        self.get(tool).map(|resolved| resolved.path).ok_or_else(|| {
            text!(
                format!(
                    "{} introuvable : téléchargez-le depuis les Réglages.",
                    tool.label()
                ),
                format!("{} not found: download it from Settings.", tool.label()),
            )
        })
    }

    pub fn local_dir(&self) -> &Path {
        &self.local_dir
    }

    /// FFmpeg and FFprobe are required; yt-dlp is optional.
    pub fn needs_setup(&self) -> bool {
        self.get(Tool::Ffmpeg).is_none() || self.get(Tool::Ffprobe).is_none()
    }

    pub fn report(&self) -> BinariesReport {
        let status = |tool| {
            let resolved = self.get(tool);
            BinaryStatus {
                found: resolved.is_some(),
                is_system: resolved.as_ref().is_some_and(|r| r.system),
                path: resolved.map(|r| r.path.display().to_string()),
            }
        };
        BinariesReport {
            ffmpeg: status(Tool::Ffmpeg),
            ffprobe: status(Tool::Ffprobe),
            ytdlp: status(Tool::Ytdlp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn touch(dir: &Path, tool: Tool) -> PathBuf {
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(tool.file_name());
        fs::write(&path, b"").unwrap();
        path
    }

    #[test]
    fn private_dir_wins_over_system() {
        let root = env::temp_dir().join(format!("vidmix-locate-{}", std::process::id()));
        let private = root.join("private");
        let system = root.join("system");
        let expected = touch(&private, Tool::Ffmpeg);
        touch(&system, Tool::Ffmpeg);
        touch(&system, Tool::Ffprobe);

        let ffmpeg = locate(
            Tool::Ffmpeg,
            std::slice::from_ref(&private),
            std::slice::from_ref(&system),
        )
        .unwrap();
        let ffprobe = locate(
            Tool::Ffprobe,
            std::slice::from_ref(&private),
            std::slice::from_ref(&system),
        )
        .unwrap();

        assert_eq!(
            ffmpeg,
            Resolved {
                path: expected,
                system: false
            }
        );
        assert!(ffprobe.system);
        assert_eq!(locate(Tool::Ytdlp, &[private], &[system]), None);
        fs::remove_dir_all(root).unwrap();
    }
}
