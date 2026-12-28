use std::{env, fs, path::PathBuf};

fn path() -> Option<PathBuf> {
    #[cfg(windows)]
    let root = PathBuf::from(env::var_os("LOCALAPPDATA")?);
    #[cfg(not(windows))]
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))?;
    Some(root.join("asta").join("theme"))
}

pub fn dark() -> bool {
    path()
        .and_then(|p| fs::read_to_string(p).ok())
        .is_some_and(|v| v.trim() == "dark")
}

pub fn save(dark: bool) {
    if let Some(file) = path() {
        let value = if dark { "dark" } else { "light" };
        if let Err(error) =
            fs::create_dir_all(file.parent().unwrap()).and_then(|_| fs::write(file, value))
        {
            eprintln!("Tema gagal disimpan: {error}");
        }
    }
}
