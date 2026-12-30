use std::collections::VecDeque;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const CAPACITY: usize = 512;
const TTL: Duration = Duration::from_secs(120);
const DENIED: &str = "Leitura negada. Arraste a lista .txt novamente.";

#[derive(Default)]
pub struct DropGrants {
    entries: VecDeque<(PathBuf, PathBuf, Instant)>,
}

fn is_txt(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
}

impl DropGrants {
    pub fn allow(&mut self, path: &Path) {
        if path.is_absolute() && is_txt(path) {
            if let Ok(target) = path.canonicalize() {
                self.register(path.to_owned(), target, Instant::now());
            }
        }
    }

    fn register(&mut self, path: PathBuf, target: PathBuf, now: Instant) {
        if !is_txt(&path) || !is_txt(&target) {
            return;
        }
        self.entries
            .retain(|(old, _, at)| *old != path && now.duration_since(*at) < TTL);
        if self.entries.len() >= CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back((path, target, now));
    }

    pub fn read(&mut self, path: &Path) -> Result<String, String> {
        self.entries.retain(|(_, _, at)| at.elapsed() < TTL);
        let index = self
            .entries
            .iter()
            .position(|(raw, _, _)| raw == path)
            .ok_or(DENIED)?;
        let target = &self.entries[index].1;
        if path.canonicalize().map_err(|_| DENIED)? != *target || !target.is_file() {
            return Err(DENIED.into());
        }
        let file = File::open(target).map_err(|_| "Não foi possível abrir a lista")?;
        let metadata = file.metadata().map_err(|_| DENIED)?;
        if !metadata.is_file() {
            return Err(DENIED.into());
        }
        if metadata.len() > MAX_BYTES {
            return Err("Lista .txt muito grande".into());
        }
        let text = read_list(file)?;
        self.entries.remove(index);
        Ok(text)
    }
}

fn read_list(reader: impl Read) -> Result<String, String> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Falha ao ler a lista .txt")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Lista .txt muito grande".into());
    }
    String::from_utf8(bytes).map_err(|_| "Salve a lista .txt em UTF-8".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_bad_input_and_consumes_only_once() {
        let path = std::env::temp_dir().join(format!("{}.TXT", uuid::Uuid::new_v4()));
        std::fs::write(&path, [0xff]).unwrap();
        let mut grants = DropGrants::default();
        assert!(grants.read(&path).is_err());
        grants.allow(&path);
        assert!(grants.read(&path).is_err());
        std::fs::File::create(&path)
            .unwrap()
            .set_len(MAX_BYTES + 1)
            .unwrap();
        assert!(grants.read(&path).is_err());
        std::fs::write(&path, "ok").unwrap();
        assert_eq!(grants.read(&path).unwrap(), "ok");
        assert!(grants.read(&path).is_err());
        grants.allow(&path);
        grants.entries[0].2 -= TTL;
        assert!(grants.read(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn grants_are_bounded_and_require_two_txt_paths() {
        let mut grants = DropGrants::default();
        let now = Instant::now();
        grants.register("file.txt".into(), "other.bin".into(), now);
        assert!(grants.entries.is_empty());
        for i in 0..=CAPACITY {
            let path = PathBuf::from(format!("{i}.txt"));
            grants.register(path.clone(), path, now);
        }
        assert_eq!(grants.entries.len(), CAPACITY);
        assert_eq!(grants.entries[0].0, PathBuf::from("1.txt"));
    }

    #[test]
    fn bounds_reads_even_if_metadata_is_stale() {
        assert!(read_list(std::io::repeat(b'a')).is_err());
    }
}
