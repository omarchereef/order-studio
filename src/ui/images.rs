//! Gives the pictures of the data folder to the window: `os://data/uploads/x.png?w=320`, read and made smaller in
//! the background, so big photos cost little memory.
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};

use blitz_traits::net::{Bytes, NetHandler, NetProvider, NetWaker, Request};

use crate::paths::Paths;

type Job = (Request, Box<dyn NetHandler>, usize);

pub struct Pictures(Mutex<mpsc::Sender<Job>>);

impl Pictures {
    pub fn new(paths: Paths, waker: Option<Arc<dyn NetWaker>>) -> Arc<Self> {
        let (jobs, inbox) = mpsc::channel::<Job>();
        std::thread::spawn(move || {
            while let Ok((request, handler, doc)) = inbox.recv() {
                let url = request.url;
                let width = url.query_pairs().find(|(k, _)| k == "w").and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
                let path = percent(url.path());
                let file = if url.scheme() == "file" { Some(url.to_file_path().unwrap_or_default()) } else { paths.upload_path(&path) };
                if let Some(bytes) = file.and_then(|f| load(&f, width)) {
                    handler.bytes(url.to_string(), Bytes::from(bytes));
                    if let Some(w) = &waker {
                        w.wake(doc);
                    }
                }
            }
        });
        Arc::new(Self(Mutex::new(jobs)))
    }
}

impl NetProvider for Pictures {
    fn fetch(&self, doc: usize, request: Request, handler: Box<dyn NetHandler>) {
        if let Ok(jobs) = self.0.lock() {
            let _ = jobs.send((request, handler, doc));
        }
    }
}

fn percent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match s.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(v) => { out.push(v); i += 3; }
            None => { out.push(b[i]); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The picture, no wider than `width` (0: as it is).
fn load(file: &Path, width: u32) -> Option<Vec<u8>> {
    let bytes = std::fs::read(file).ok()?;
    if width == 0 || file.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return Some(bytes);
    }
    let img = image::load_from_memory(&bytes).ok()?;
    if img.width() <= width {
        return Some(bytes);
    }
    let small = img.resize(width, u32::MAX, image::imageops::FilterType::Triangle);
    let mut out = Cursor::new(Vec::new());
    small.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}
