//! Lossless live output capture. The audio callback only pushes to a bounded
//! queue; a writer thread handles all allocation and disk I/O.
use crossbeam_queue::ArrayQueue;
use std::{
    fs::File,
    io::{self, BufWriter, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub struct Capture {
    samples: ArrayQueue<[f32; 2]>,
    enabled: AtomicBool,
    callbacks: AtomicUsize,
    overflow: AtomicBool,
}

impl Capture {
    pub fn new() -> Self {
        Self {
            samples: ArrayQueue::new(1 << 20),
            enabled: AtomicBool::new(false),
            callbacks: AtomicUsize::new(0),
            overflow: AtomicBool::new(false),
        }
    }

    pub fn begin_buffer(&self) -> bool {
        if !self.enabled.load(Ordering::SeqCst) {
            return false;
        }
        self.callbacks.fetch_add(1, Ordering::SeqCst);
        if !self.enabled.load(Ordering::SeqCst) {
            self.callbacks.fetch_sub(1, Ordering::SeqCst);
            return false;
        }
        true
    }

    pub fn push(&self, sample: [f32; 2]) {
        if self.samples.push(sample).is_err() {
            self.overflow.store(true, Ordering::SeqCst);
            self.enabled.store(false, Ordering::SeqCst);
        }
    }

    pub fn end_buffer(&self) {
        self.callbacks.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Default for Capture {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Recording {
    capture: Arc<Capture>,
    worker: Option<JoinHandle<Result<PathBuf, String>>>,
}

impl Recording {
    pub fn start(path: &Path, rate: u32, capture: Arc<Capture>) -> Result<Self, String> {
        let mut file = BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
        header(&mut file, rate, 0).map_err(|e| e.to_string())?;
        while capture.samples.pop().is_some() {}
        capture.overflow.store(false, Ordering::SeqCst);
        let feed = capture.clone();
        let path = path.to_owned();
        // Enable only once the writer is ready. No file operation touches audio.
        capture.enabled.store(true, Ordering::SeqCst);
        let worker = match thread::Builder::new()
            .name("wav-writer".into())
            .spawn(move || {
                let result = write_capture(&mut file, rate, &feed);
                feed.enabled.store(false, Ordering::SeqCst);
                result.map(|()| path).map_err(|e| e.to_string())
            }) {
            Ok(worker) => worker,
            Err(e) => {
                capture.enabled.store(false, Ordering::SeqCst);
                return Err(e.to_string());
            }
        };
        Ok(Self {
            capture,
            worker: Some(worker),
        })
    }

    pub fn finished(&self) -> bool {
        self.worker
            .as_ref()
            .is_none_or(|worker| worker.is_finished())
    }

    pub fn stop(mut self) -> Result<PathBuf, String> {
        self.finish()
    }

    fn finish(&mut self) -> Result<PathBuf, String> {
        self.capture.enabled.store(false, Ordering::SeqCst);
        self.worker
            .take()
            .ok_or("Recording already stopped")?
            .join()
            .map_err(|_| "WAV writer stopped unexpectedly".to_string())?
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if self.worker.is_some() {
            let _ = self.finish();
        }
    }
}

fn write_capture(file: &mut (impl Write + Seek), rate: u32, feed: &Capture) -> io::Result<()> {
    let mut frames = 0u32;
    let limit = (u32::MAX - 48) / 8;
    let mut full = false;
    loop {
        // Read completion before draining so the final callback cannot race the
        // empty-queue check. SeqCst pairs with begin_buffer/end_buffer.
        let done =
            !feed.enabled.load(Ordering::SeqCst) && feed.callbacks.load(Ordering::SeqCst) == 0;
        while let Some(sample) = feed.samples.pop() {
            if frames == limit {
                full = true;
                feed.enabled.store(false, Ordering::SeqCst);
                continue;
            }
            for channel in sample {
                file.write_all(&channel.to_le_bytes())?;
            }
            frames += 1;
        }
        if done {
            break;
        }
        thread::sleep(Duration::from_millis(4));
    }
    file.seek(SeekFrom::Start(0))?;
    header(file, rate, frames)?;
    file.flush()?;
    if feed.overflow.load(Ordering::SeqCst) {
        return Err(io::Error::other(
            "Recording buffer filled; WAV saved with missing audio. Try a faster disk.",
        ));
    }
    if full {
        return Err(io::Error::other(
            "WAV reached its 4 GB limit; recording was saved and stopped.",
        ));
    }
    Ok(())
}

// IEEE float WAV preserves every bit of the engine's f32 speaker output.
fn header(file: &mut impl Write, rate: u32, frames: u32) -> io::Result<()> {
    file.write_all(b"RIFF")?;
    file.write_all(&(48 + frames * 8).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&3u16.to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&rate.to_le_bytes())?;
    file.write_all(&(rate * 8).to_le_bytes())?;
    file.write_all(&8u16.to_le_bytes())?;
    file.write_all(&32u16.to_le_bytes())?;
    file.write_all(b"fact")?;
    file.write_all(&4u32.to_le_bytes())?;
    file.write_all(&frames.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&(frames * 8).to_le_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_preserves_samples_rate_and_final_buffer() {
        let feed = Arc::new(Capture::new());
        feed.enabled.store(true, Ordering::SeqCst);
        let writer_feed = feed.clone();
        let writer = thread::spawn(move || {
            let mut file = io::Cursor::new(Vec::new());
            header(&mut file, 96000, 0).unwrap();
            write_capture(&mut file, 96000, &writer_feed).unwrap();
            file.into_inner()
        });
        assert!(feed.begin_buffer());
        feed.enabled.store(false, Ordering::SeqCst);
        let samples = [0.0f32, -0.25, 0.12345679, 1.0, -1.0];
        for sample in samples {
            feed.push([sample, -sample]);
        }
        feed.end_buffer();
        let bytes = writer.join().unwrap();
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize,
            bytes.len() - 8
        );
        assert_eq!(u16::from_le_bytes(bytes[20..22].try_into().unwrap()), 3);
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 96000);
        assert_eq!(u32::from_le_bytes(bytes[44..48].try_into().unwrap()), 5);
        assert_eq!(u32::from_le_bytes(bytes[52..56].try_into().unwrap()), 40);
        assert_eq!(
            &bytes[56..],
            samples
                .iter()
                .flat_map(|v| [*v, -*v].into_iter().flat_map(f32::to_le_bytes))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn overflow_reports_failure_and_finalizes_partial_wav() {
        let feed = Capture {
            samples: ArrayQueue::new(1),
            ..Capture::new()
        };
        feed.push([0.25, -0.25]);
        feed.push([0.5, -0.5]);
        let mut file = io::Cursor::new(Vec::new());
        header(&mut file, 48000, 0).unwrap();
        assert!(write_capture(&mut file, 48000, &feed).is_err());
        assert_eq!(file.get_ref().len(), 64);
        assert_eq!(&file.get_ref()[56..60], &0.25f32.to_le_bytes());
    }
}
