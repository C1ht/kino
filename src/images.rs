//! Artwork loader: a small pool of worker threads fetches images (LIFO so what's
//! on screen now wins), caches the bytes on disk, decodes off the UI thread and
//! hands back pixels that get uploaded as egui textures.

use crate::jf::Client;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

enum Slot {
    Pending,
    Ready(TextureHandle, u64),
    Failed,
}

struct Shared {
    queue: Mutex<Vec<String>>,
    cv: Condvar,
    done: Mutex<Vec<(String, Option<ColorImage>)>>,
    client: Mutex<Option<Client>>,
}

pub struct Images {
    shared: Arc<Shared>,
    slots: HashMap<String, Slot>,
    frame: u64,
}

const MAX_TEXTURES: usize = 700;
const WORKERS: usize = 6;

fn disk_path(url: &str) -> PathBuf {
    // Strip the host so the same artwork survives a server address change.
    let key = url.split_once("/Items/").map(|(_, r)| r).unwrap_or(url);
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    crate::config::cache_dir().join("img").join(format!("{h:016x}"))
}

impl Images {
    pub fn new(ctx: &egui::Context) -> Self {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Vec::new()),
            cv: Condvar::new(),
            done: Mutex::new(Vec::new()),
            client: Mutex::new(None),
        });
        let _ = std::fs::create_dir_all(crate::config::cache_dir().join("img"));
        for _ in 0..WORKERS {
            let sh = shared.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                loop {
                    let url = {
                        let mut q = sh.queue.lock().unwrap();
                        while q.is_empty() {
                            q = sh.cv.wait(q).unwrap();
                        }
                        q.pop().unwrap()
                    };
                    let img = load(&sh, &url);
                    sh.done.lock().unwrap().push((url, img));
                    ctx.request_repaint();
                }
            });
        }
        Images { shared, slots: HashMap::new(), frame: 0 }
    }

    pub fn set_client(&self, c: Option<Client>) {
        *self.shared.client.lock().unwrap() = c;
    }

    /// Call once per frame: uploads finished images and evicts old ones.
    pub fn begin_frame(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        let done: Vec<_> = std::mem::take(&mut *self.shared.done.lock().unwrap());
        for (url, img) in done {
            let slot = match img {
                Some(ci) => Slot::Ready(ctx.load_texture(&url, ci, TextureOptions::LINEAR), self.frame),
                None => Slot::Failed,
            };
            self.slots.insert(url, slot);
        }
        let ready = self.slots.values().filter(|s| matches!(s, Slot::Ready(..))).count();
        if ready > MAX_TEXTURES {
            let mut ages: Vec<(u64, String)> = self
                .slots
                .iter()
                .filter_map(|(k, s)| match s {
                    Slot::Ready(_, f) => Some((*f, k.clone())),
                    _ => None,
                })
                .collect();
            ages.sort();
            for (_, k) in ages.into_iter().take(ready - MAX_TEXTURES + 50) {
                self.slots.remove(&k);
            }
        }
    }

    /// Texture for `url`, requesting it if needed. None while loading or on failure.
    pub fn get(&mut self, url: &str) -> Option<&TextureHandle> {
        let frame = self.frame;
        if !self.slots.contains_key(url) {
            self.slots.insert(url.to_string(), Slot::Pending);
            self.shared.queue.lock().unwrap().push(url.to_string());
            self.shared.cv.notify_one();
            return None;
        }
        match self.slots.get_mut(url) {
            Some(Slot::Ready(t, f)) => {
                *f = frame;
                Some(t)
            }
            _ => None,
        }
    }

    pub fn failed(&self, url: &str) -> bool {
        matches!(self.slots.get(url), Some(Slot::Failed))
    }

    /// Re-prioritise: move queued requests for `url` to the front.
    pub fn bump(&self, url: &str) {
        let mut q = self.shared.queue.lock().unwrap();
        if let Some(i) = q.iter().position(|u| u == url) {
            let u = q.remove(i);
            q.push(u);
        }
    }
}

fn load(sh: &Shared, url: &str) -> Option<ColorImage> {
    let path = disk_path(url);
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(_) => {
            let client = sh.client.lock().unwrap().clone()?;
            let b = client.fetch_bytes(url).ok()?;
            let _ = std::fs::write(&path, &b);
            b
        }
    };
    let img = image::load_from_memory(&bytes).ok()?;
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}
