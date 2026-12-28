// Only the most visited pages are retained. No titles, search queries or fragments.
use std::{env, fs, io, path::PathBuf};

const LIMIT: usize = 48;

#[derive(Default)]
pub struct Frequent {
    entries: Vec<(u32, String)>,
    file: Option<PathBuf>,
}

fn page(url: &str) -> Option<&str> {
    let url = url.split(['?', '#']).next()?;
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split('/').next()?;
    if host.is_empty()
        || host.contains('@')
        || host == "html.duckduckgo.com"
        || url.len() > 512
        || url.contains(['\\', '\t'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    Some(url)
}

pub fn label(url: &str) -> &str {
    let address = url.split_once("://").map_or(url, |(_, rest)| rest);
    address
        .trim_end_matches('/')
        .strip_prefix("www.")
        .unwrap_or(address.trim_end_matches('/'))
}

impl Frequent {
    pub fn load() -> Self {
        #[cfg(windows)]
        let root = env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let root = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/share")));
        let file = root.map(|path| path.join("asta/frequent.tsv"));
        let entries = file
            .as_ref()
            .map(|path| Self::read(path))
            .unwrap_or_default();
        Self { entries, file }
    }

    fn read(path: &std::path::Path) -> Vec<(u32, String)> {
        fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let (count, url) = line.split_once('\t')?;
                Some((count.parse().ok()?, page(url)?.to_owned()))
            })
            .take(LIMIT)
            .collect()
    }

    pub fn top(&self) -> Vec<&str> {
        self.entries
            .iter()
            .take_while(|(count, _)| *count >= 2)
            .take(3)
            .map(|(_, url)| url.as_str())
            .collect()
    }

    fn add(&mut self, url: &str) {
        let count = self
            .entries
            .iter()
            .position(|(_, item)| item == url)
            .map(|i| self.entries.remove(i).0)
            .unwrap_or(0);
        if self.entries.len() == LIMIT {
            self.entries.pop();
        }
        self.entries
            .insert(0, (count.saturating_add(1), url.to_owned()));
        self.entries.sort_by_key(|item| std::cmp::Reverse(item.0));
    }

    pub fn record(&mut self, uri: &str) -> io::Result<()> {
        let Some(url) = page(uri) else { return Ok(()) };
        let Some(path) = self.file.clone() else {
            self.add(url);
            return Ok(());
        };
        fs::create_dir_all(path.parent().unwrap())?;
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.try_lock()?;
        #[cfg(windows)]
        {
            self.entries = Self::read(&path);
        }
        self.add(url);
        let data = self
            .entries
            .iter()
            .map(|(n, u)| format!("{n}\t{u}\n"))
            .collect::<String>();
        let tmp = path.with_extension("tmp");
        let mut options = fs::File::options();
        options.create(true).truncate(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write;
        options.open(&tmp)?.write_all(data.as_bytes())?;
        fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranking_omits_queries_and_single_visits() {
        let mut pages = Frequent::default();
        for path in ["a?token=x", "b", "b#anchor", "c", "a", "b"] {
            pages
                .record(&format!("https://example.org/{path}"))
                .unwrap();
        }
        assert_eq!(
            pages.top(),
            ["https://example.org/b", "https://example.org/a"]
        );
        for url in [
            "file:///tmp/test",
            "https://user:pass@example.org/",
            "https://html.duckduckgo.com/html/?q=test",
        ] {
            assert_eq!(page(url), None);
        }
        for i in 0..80 {
            pages.record(&format!("https://example.org/{i}")).unwrap();
        }
        assert_eq!(pages.entries.len(), LIMIT);
        assert_eq!(pages.top().len(), 2);
    }
}
