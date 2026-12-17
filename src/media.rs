use eframe::egui::{ColorImage, Context};
use image::{AnimationDecoder, ImageDecoder, ImageFormat, ImageReader};
use std::{
    fs::File,
    io::BufReader,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

pub const EXT: &[&str] = &[
    "jpg", "jpeg", "jpe", "png", "gif", "bmp", "tif", "tiff", "webp",
];
const BUDGET: u64 = 192 * 1024 * 1024;
pub struct Photo {
    pub frames: Vec<(ColorImage, Duration)>,
    pub format: String,
    pub bytes: u64,
}
type Load = Result<Photo, String>;
fn decode(path: &Path) -> Result<Photo, Box<dyn std::error::Error>> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    let format = reader.format().ok_or("Unknown format")?;
    let (w, h) = reader.into_dimensions()?;
    let size = u64::from(w) * u64::from(h);
    if size == 0 || size > BUDGET / 4 || w.max(h) > 16384 {
        return Err("Image exceeds viewing limits".into());
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(BUDGET);
    let mut frames = vec![];
    if format == ImageFormat::Gif {
        let mut gif = image::codecs::gif::GifDecoder::new(BufReader::new(File::open(path)?))?;
        gif.set_limits(limits)?;
        for frame in gif.into_frames() {
            let frame = frame?;
            if frames.len() >= 2000 || (frames.len() as u64 + 1) * size * 4 > BUDGET {
                return Err("Animation exceeds viewing limits".into());
            }
            let (n, d) = frame.delay().numer_denom_ms();
            frames.push((
                ColorImage::from_rgba_unmultiplied([w as usize, h as usize], frame.buffer()),
                Duration::from_millis((n / d).max(10) as u64),
            ));
        }
    } else {
        let mut reader = ImageReader::open(path)?;
        reader.set_format(format);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        if decoder.total_bytes() > BUDGET {
            return Err("Image exceeds viewing limits".into());
        }
        let orientation = decoder.orientation()?;
        let mut image = image::DynamicImage::from_decoder(decoder)?;
        image.apply_orientation(orientation);
        let rgba = image.into_rgba8();
        frames.push((
            ColorImage::from_rgba_unmultiplied(
                [rgba.width() as usize, rgba.height() as usize],
                &rgba,
            ),
            Duration::ZERO,
        ));
    }
    if frames.is_empty() {
        return Err("Empty image".into());
    }
    Ok(Photo {
        frames,
        format: format!("{format:?}").to_uppercase(),
        bytes: path.metadata()?.len(),
    })
}
#[link(name = "shlwapi")]
unsafe extern "system" {
    fn StrCmpLogicalW(a: *const u16, b: *const u16) -> i32;
}
fn folder(path: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = path
        .parent()
        .and_then(|p| p.read_dir().ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|e| EXT.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
                && p.is_file()
        })
        .map(|p| {
            let name: Vec<u16> = p.file_name().unwrap().encode_wide().chain([0]).collect();
            (name, p)
        })
        .collect();
    // Both names are nul-terminated UTF-16 and live through the comparison.
    files.sort_by(|a, b| unsafe { StrCmpLogicalW(a.0.as_ptr(), b.0.as_ptr()) }.cmp(&0));
    files.into_iter().map(|(_, p)| p).collect()
}

#[derive(Default)]
struct State {
    generation: u64,
    pending: Option<(PathBuf, bool)>,
    result: Option<Load>,
    files: Option<Vec<PathBuf>>,
}
pub struct Worker {
    state: Arc<Mutex<State>>,
    thread: std::thread::Thread,
}
impl Worker {
    pub fn new(ctx: Context) -> Self {
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        let worker = std::thread::spawn(move || {
            loop {
                let job = {
                    let mut s = shared.lock().unwrap();
                    s.pending.take().map(|j| (s.generation, j))
                };
                let Some((id, (path, scan))) = job else {
                    std::thread::park();
                    continue;
                };
                let result = decode(&path).map_err(|e| e.to_string());
                {
                    let mut s = shared.lock().unwrap();
                    if id != s.generation {
                        continue;
                    }
                    s.result = Some(result);
                }
                ctx.request_repaint();
                if scan {
                    let files = folder(&path);
                    let mut s = shared.lock().unwrap();
                    if s.generation == id {
                        s.files = Some(files);
                        drop(s);
                        ctx.request_repaint();
                    }
                }
            }
        });
        Self {
            state,
            thread: worker.thread().clone(),
        }
    }
    pub fn request(&self, path: PathBuf, scan: bool) {
        let mut s = self.state.lock().unwrap();
        s.generation += 1;
        s.pending = Some((path, scan));
        s.result = None;
        s.files = None;
        self.thread.unpark();
    }
    pub fn take(&self) -> (Option<Load>, Option<Vec<PathBuf>>) {
        let mut s = self.state.lock().unwrap();
        (s.result.take(), s.files.take())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural_order() {
        let a: Vec<_> = "2.jpg\0".encode_utf16().collect();
        let b: Vec<_> = "10.jpg\0".encode_utf16().collect();
        assert!(unsafe { StrCmpLogicalW(a.as_ptr(), b.as_ptr()) } < 0);
    }
    #[test]
    fn mixed_folder() {
        let Ok(dir) = std::env::var("STILL_FIXTURES") else {
            return;
        };
        let dir = Path::new(&dir);
        let files = folder(&dir.join("2.jpg"));
        assert_eq!(files.len(), 8);
        assert!(files[0].ends_with("2.jpg"));
        assert!(files[1].ends_with("10.png"));
        for f in files {
            let result = decode(&f);
            if f.ends_with("bad.jpg") {
                assert!(result.is_err());
                continue;
            }
            let photo = result.unwrap();
            if f.ends_with("2.jpg") {
                assert_eq!(photo.frames[0].0.resolution(), [480, 640])
            }
            if f.ends_with("10.png") {
                assert_eq!(photo.frames[0].0.pixels()[0].a(), 0)
            }
            if f.ends_with("motion.gif") {
                assert_eq!(photo.frames.len(), 3)
            }
        }
    }
}
