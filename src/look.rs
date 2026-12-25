use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Classic,
    Midnight,
}

impl Look {
    pub const ALL: [Look; 2] = [Look::Classic, Look::Midnight];

    fn name(self) -> &'static str {
        match self {
            Look::Classic => "classic",
            Look::Midnight => "midnight",
        }
    }

    pub fn named(name: &str) -> Option<Look> {
        Look::ALL.into_iter().find(|look| look.name() == name.trim())
    }

    pub fn load() -> Look {
        place().and_then(|path| std::fs::read_to_string(path).ok()).and_then(|name| Look::named(&name)).unwrap_or_default()
    }

    pub fn save(self) -> std::io::Result<()> {
        let path = place().ok_or(std::io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(path.parent().unwrap_or(&path))?;
        std::fs::write(path, self.name())
    }
}

fn place() -> Option<PathBuf> {
    Some(settings_dir()?.join("look"))
}

pub(crate) fn settings_dir() -> Option<PathBuf> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    let base = if cfg!(target_os = "macos") {
        folder("HOME")?.join("Library/Application Support")
    } else if cfg!(windows) {
        folder("APPDATA")?
    } else {
        folder("XDG_CONFIG_HOME").or_else(|| Some(folder("HOME")?.join(".config")))?
    };
    Some(base.join("sift"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_is_found_by_its_name() {
        assert!(Look::ALL.into_iter().all(|look| Look::named(&format!("{}\n", look.name())) == Some(look)));
        assert_eq!(Look::named("glass"), None);
    }
}
