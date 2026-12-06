use std::{
    collections::HashSet,
    fs::File,
    io::Read,
    num::NonZeroUsize,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::SystemTime,
};

use lru::LruCache;
use plico::{Bitmap, ImageAsset};
use plico_desktop::WakeCallback;
use plico_renderer::image::{DecodeLimits, RasterImage};
use sha2::{Digest, Sha256};

use crate::thumbnails::{MAX_SIDE, ThumbnailCache};

const MAX_SOURCE_BYTES: u64 = 8 * 1024 * 1024;
const CACHE_ENTRIES: usize = 64;
const PENDING_LIMIT: usize = 16;

#[derive(Clone, PartialEq)]
pub(crate) enum Picture {
    Vector(ImageAsset),
    Raster(Bitmap),
}

#[derive(Clone)]
pub(crate) struct Cover(Arc<Source>);

struct Source {
    id: u64,
    path: PathBuf,
    raster_key: Mutex<Option<(FileStamp, String)>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    size: u64,
    modified: SystemTime,
}

impl Cover {
    pub(crate) fn find(paths: &[PathBuf]) -> Option<Self> {
        let path = paths.iter().find(|path| {
            path.metadata().is_ok_and(|metadata| {
                metadata.is_file() && (1..=MAX_SOURCE_BYTES).contains(&metadata.len())
            })
        })?;
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        Some(Self(Arc::new(Source {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            path: path.clone(),
            raster_key: Mutex::new(None),
        })))
    }

    pub(crate) fn id(&self) -> u64 {
        self.0.id
    }

    fn load(
        &self,
        mut cache: Option<&mut ThumbnailCache>,
        isolate_sources: bool,
    ) -> Option<Picture> {
        let file = File::open(&self.0.path).ok()?;
        let metadata = file.metadata().ok()?;
        let stamp = metadata.modified().ok().map(|modified| FileStamp {
            size: metadata.len(),
            modified,
        });
        if let Some((previous, key)) = self.0.raster_key.lock().unwrap().as_ref()
            && stamp == Some(*previous)
            && let Some(bitmap) = cache.as_mut().and_then(|cache| cache.get(key))
        {
            return Some(Picture::Raster(bitmap));
        }

        let mut bytes = Vec::new();
        file.take(MAX_SOURCE_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_SOURCE_BYTES {
            return None;
        }
        if bytes
            .strip_prefix(&[0xef, 0xbb, 0xbf])
            .unwrap_or(&bytes)
            .trim_ascii_start()
            .starts_with(b"<")
        {
            return Some(Picture::Vector(ImageAsset::from_bytes(&bytes)));
        }

        let mut hash = Sha256::new();
        hash.update(&bytes);
        // Demo games share JPEG templates but exercise a cold decode independently.
        if isolate_sources {
            hash.update(self.id().to_le_bytes());
        }
        let key = hex::encode(hash.finalize());
        *self.0.raster_key.lock().unwrap() = stamp.map(|stamp| (stamp, key.clone()));
        if let Some(bitmap) = cache.as_mut().and_then(|cache| cache.get(&key)) {
            return Some(Picture::Raster(bitmap));
        }

        let image =
            RasterImage::decode_scaled_with_limits(&bytes, DecodeLimits::default(), MAX_SIDE)
                .ok()?;
        let data = &image.brush().image;
        let bitmap = Bitmap::from_rgba(data.width, data.height, image.rgba().to_vec()).ok()?;
        if let Some(cache) = cache {
            cache.put(&key, &bitmap);
        }
        Some(Picture::Raster(bitmap))
    }
}

struct Worker {
    requests: mpsc::Sender<Cover>,
    results: mpsc::Receiver<(u64, Option<Picture>)>,
}

pub(crate) struct CoverCache {
    // Limit decoded thumbnails held after their cards leave the viewport.
    images: LruCache<u64, Option<Picture>>,
    pending: HashSet<u64>,
    worker: Option<Worker>,
    disk_root: Option<PathBuf>,
    isolate_sources: bool,
}

impl CoverCache {
    pub(crate) fn new(disk_root: Option<PathBuf>) -> Self {
        Self {
            images: LruCache::new(NonZeroUsize::new(CACHE_ENTRIES).unwrap()),
            pending: HashSet::new(),
            worker: None,
            disk_root,
            isolate_sources: false,
        }
    }

    pub(crate) fn isolate_sources(&mut self) {
        self.isolate_sources = true;
    }

    pub(crate) fn start(&mut self, wake: WakeCallback) {
        self.start_with_hook(wake, || {});
    }

    pub(crate) fn start_with_hook(
        &mut self,
        wake: WakeCallback,
        mut before_load: impl FnMut() + Send + 'static,
    ) {
        if self.worker.is_some() {
            return;
        }

        let (requests, jobs) = mpsc::channel::<Cover>();
        let (updates, results) = mpsc::channel();
        let disk_root = self.disk_root.take();
        let isolate_sources = self.isolate_sources;
        std::thread::spawn(move || {
            let mut disk = disk_root.and_then(|path| ThumbnailCache::open(&path).ok());
            for cover in jobs {
                before_load();
                if updates
                    .send((cover.id(), cover.load(disk.as_mut(), isolate_sources)))
                    .is_err()
                {
                    break;
                }
                wake();
            }
        });
        self.worker = Some(Worker { requests, results });
    }

    pub(crate) fn get(&mut self, cover: &Cover) -> Option<Option<Picture>> {
        if let Some(bitmap) = self.images.get(&cover.id()) {
            return Some(bitmap.clone());
        }

        // Limit queued and completed work together so rapid scrolling stays responsive.
        if self.pending.len() < PENDING_LIMIT
            && let Some(worker) = &self.worker
            && !self.pending.contains(&cover.id())
            && worker.requests.send(cover.clone()).is_ok()
        {
            self.pending.insert(cover.id());
        }
        None
    }

    pub(crate) fn poll(&mut self) -> bool {
        let Some(worker) = &self.worker else {
            return false;
        };
        let mut changed = false;
        for (id, image) in worker.results.try_iter() {
            self.pending.remove(&id);
            self.images.put(id, image);
            changed = true;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn disk_hit_reuses_pixels_across_sources_and_relaunches() {
        let profile = tempfile::tempdir().unwrap();
        let bytes = include_bytes!("../assets/demo/cover-0.jpg");
        let first = profile.path().join("first.jpg");
        let second = profile.path().join("second.jpg");
        std::fs::write(&first, bytes).unwrap();
        std::fs::write(&second, bytes).unwrap();

        let mut cache = ThumbnailCache::open(profile.path()).unwrap();
        let initial = Cover::find(&[first]).unwrap();
        assert!(matches!(
            initial.load(Some(&mut cache), false),
            Some(Picture::Raster(_))
        ));
        let key = hex::encode(Sha256::digest(bytes));
        let marker = Bitmap::from_rgba(1, 1, vec![17, 0, 0, 255]).unwrap();
        cache.put(&key, &marker);
        drop(cache);

        let mut cache = ThumbnailCache::open(profile.path()).unwrap();
        let same_content = Cover::find(std::slice::from_ref(&second)).unwrap();
        let Some(Picture::Raster(hit)) = same_content.load(Some(&mut cache), false) else {
            panic!("expected cached pixels");
        };
        assert_eq!(hit, marker);

        std::fs::write(&second, include_bytes!("../assets/demo/cover-1.jpg")).unwrap();
        let Some(Picture::Raster(replacement)) = same_content.load(Some(&mut cache), false) else {
            panic!("expected a thumbnail from the replacement");
        };
        assert_ne!(replacement, marker);
    }

    #[test]
    fn demo_covers_have_independent_disk_entries() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("cover.jpg");
        std::fs::write(&path, include_bytes!("../assets/demo/cover-0.jpg")).unwrap();
        let directory = root.path().join(format!("covers-rgba-{MAX_SIDE}-v1"));
        let mut cache = ThumbnailCache::open(root.path()).unwrap();
        let first = Cover::find(std::slice::from_ref(&path)).unwrap();
        let second = Cover::find(&[path]).unwrap();
        assert!(first.load(Some(&mut cache), true).is_some());
        assert!(first.load(Some(&mut cache), true).is_some());
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        assert!(second.load(Some(&mut cache), true).is_some());
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 2);
    }

    #[test]
    fn thumbnail_is_decoded_once_on_the_worker() {
        let profile = tempfile::tempdir().unwrap();
        let path = profile.path().join("cover.jpg");
        std::fs::write(&path, include_bytes!("../assets/demo/cover-0.jpg")).unwrap();
        let source = Cover::find(&[path]).unwrap();
        let mut cache = CoverCache::new(None);
        let (wake_tx, wake_rx) = mpsc::channel();
        cache.start(Arc::new(move || {
            let _ = wake_tx.send(());
        }));

        assert!(cache.get(&source).is_none());
        assert!(cache.get(&source).is_none());
        assert_eq!(cache.pending.len(), 1);
        wake_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(cache.poll());

        let Some(Some(Picture::Raster(frame))) = cache.get(&source) else {
            panic!("expected a raster cover");
        };
        assert!(frame.dimensions().into_iter().all(|side| side <= MAX_SIDE));
        assert!(cache.pending.is_empty());
    }
}
