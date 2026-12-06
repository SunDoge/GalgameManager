//! Profile-local cache for display-sized RGBA pixels.
use lru::LruCache;
use plico::Bitmap;
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    num::NonZeroUsize,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub(crate) const MAX_SIDE: u32 = 512;
const HEADER_SIZE: usize = 8;
const MAX_FILE_SIZE: usize = HEADER_SIZE + MAX_SIDE as usize * MAX_SIDE as usize * 4;
// Each entry occupies at most 1 MiB of pixel data.
const ENTRIES: NonZeroUsize = NonZeroUsize::new(256).unwrap();

pub(crate) struct ThumbnailCache {
    directory: PathBuf,
    entries: LruCache<PathBuf, ()>,
}

impl ThumbnailCache {
    pub(crate) fn open(root: &Path) -> io::Result<Self> {
        // Version the layout and resampling policy together.
        let directory = root.join(format!("covers-rgba-{MAX_SIDE}-v1"));
        fs::create_dir_all(&directory)?;
        let mut existing: Vec<_> = fs::read_dir(&directory)?
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let path = entry.path();
                let name = path.file_stem()?.to_str()?;
                if path.extension()?.to_str()? != "rgba"
                    || name.len() != 64
                    || !name.bytes().all(|byte| byte.is_ascii_hexdigit())
                {
                    return None;
                }
                let metadata = entry.metadata().ok()?;
                metadata
                    .is_file()
                    .then(|| (metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH), path))
            })
            .collect();
        existing.sort_unstable();
        let mut cache = Self {
            directory,
            entries: LruCache::new(ENTRIES),
        };
        for (_, path) in existing {
            cache.record(path);
        }
        Ok(cache)
    }

    pub(crate) fn get(&mut self, key: &str) -> Option<Bitmap> {
        let path = self.path(key);
        self.entries.get(&path)?;
        let file = File::options()
            .read(true)
            .write(true)
            .open(&path)
            .or_else(|_| File::open(&path))
            .ok()?;
        if let Some(bitmap) = read_pixels(&file) {
            let _ = file.set_modified(SystemTime::now());
            return Some(bitmap);
        }
        drop(file);
        self.entries.pop(&path);
        let _ = fs::remove_file(path);
        None
    }

    pub(crate) fn put(&mut self, key: &str, bitmap: &Bitmap) {
        let path = self.path(key);
        let write = || -> io::Result<()> {
            let mut temporary = tempfile::NamedTempFile::new_in(&self.directory)?;
            for dimension in bitmap.dimensions() {
                temporary.write_all(&dimension.to_le_bytes())?;
            }
            temporary.write_all(bitmap.pixels())?;
            temporary.persist(&path)?;
            Ok(())
        };
        if write().is_ok() {
            self.record(path);
        }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.directory.join(format!("{key}.rgba"))
    }

    fn record(&mut self, path: PathBuf) {
        if let Some((removed, ())) = self.entries.push(path.clone(), ())
            && removed != path
        {
            let _ = fs::remove_file(removed);
        }
    }
}

fn read_pixels(mut file: &File) -> Option<Bitmap> {
    let length = file.metadata().ok()?.len();
    if length > MAX_FILE_SIZE as u64 {
        return None;
    }

    let mut header = [0; HEADER_SIZE];
    file.read_exact(&mut header).ok()?;
    let width = u32::from_le_bytes(header[..4].try_into().ok()?);
    let height = u32::from_le_bytes(header[4..].try_into().ok()?);
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return None;
    }
    let pixel_count = (width * height * 4) as usize;
    if length != (HEADER_SIZE + pixel_count) as u64 {
        return None;
    }
    let mut pixels = vec![0; pixel_count];
    file.read_exact(&mut pixels).ok()?;
    Bitmap::from_rgba(width, height, pixels).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_cache_evicts_the_least_recently_used_entry() {
        let root = tempfile::tempdir().unwrap();
        let mut cache = ThumbnailCache::open(root.path()).unwrap();
        let pixel = Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).unwrap();
        for i in 0..ENTRIES.get() {
            cache.put(&format!("{i:064x}"), &pixel);
        }
        let first = format!("{:064x}", 0);
        let second = format!("{:064x}", 1);
        assert!(cache.get(&first).is_some());
        cache.put(&format!("{:064x}", ENTRIES.get()), &pixel);
        assert!(cache.path(&first).exists());
        assert!(!cache.path(&second).exists());
        assert_eq!(
            fs::read_dir(&cache.directory).unwrap().count(),
            ENTRIES.get()
        );
    }

    #[test]
    fn disk_cache_survives_reopening_and_rejects_an_invalid_entry() {
        let root = tempfile::tempdir().unwrap();
        let key = &"1".repeat(64);
        let pixels = Bitmap::from_rgba(2, 1, vec![42; 8]).unwrap();
        let mut cache = ThumbnailCache::open(root.path()).unwrap();
        cache.put(key, &pixels);
        drop(cache);

        let mut cache = ThumbnailCache::open(root.path()).unwrap();
        assert_eq!(cache.get(key), Some(pixels));
        fs::write(cache.path(key), u32::MAX.to_le_bytes()).unwrap();
        assert!(cache.get(key).is_none());
        assert!(!cache.path(key).exists());
    }
}
