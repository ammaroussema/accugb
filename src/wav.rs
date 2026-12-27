// wav support for audio recording!!
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub struct WavWriter {
    writer: BufWriter<File>,
    path: PathBuf,
    sample_rate: u32,
    data_bytes: u32,
    finished: bool,
}

impl WavWriter {
    pub fn create(path: &Path, sample_rate: u32) -> std::io::Result<Self> {
        let file = File::create(path)?;
        let mut w = BufWriter::new(file);
        let sr = sample_rate.max(1);
        let channels: u16 = 2;
        let bits_per_sample: u16 = 16;
        let block_align = channels * (bits_per_sample / 8);
        let byte_rate = sr * block_align as u32;

        w.write_all(b"RIFF")?;
        w.write_all(&36u32.to_le_bytes())?;
        w.write_all(b"WAVE")?;

        w.write_all(b"fmt ")?;
        w.write_all(&16u32.to_le_bytes())?;
        w.write_all(&1u16.to_le_bytes())?;
        w.write_all(&channels.to_le_bytes())?;
        w.write_all(&sr.to_le_bytes())?;
        w.write_all(&byte_rate.to_le_bytes())?;
        w.write_all(&block_align.to_le_bytes())?;
        w.write_all(&bits_per_sample.to_le_bytes())?;

        w.write_all(b"data")?;
        w.write_all(&0u32.to_le_bytes())?;

        Ok(Self {
            writer: w,
            path: path.to_path_buf(),
            sample_rate: sr,
            data_bytes: 0,
            finished: false,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn recorded_seconds(&self) -> f64 {
        let frames = self.data_bytes as f64 / 4.0;
        frames / self.sample_rate as f64
    }

    pub fn write_samples(&mut self, samples: &[f32]) -> std::io::Result<()> {
        if samples.is_empty() {
            return Ok(());
        }
        let mut buf = Vec::with_capacity(samples.len() * 2);
        for chunk in samples.chunks_exact(2) {
            let l = (chunk[0].clamp(-1.0, 1.0) * 32767.0) as i16;
            let r = (chunk[1].clamp(-1.0, 1.0) * 32767.0) as i16;
            buf.extend_from_slice(&l.to_le_bytes());
            buf.extend_from_slice(&r.to_le_bytes());
        }
        self.writer.write_all(&buf)?;
        self.data_bytes = self.data_bytes.saturating_add(buf.len() as u32);
        Ok(())
    }

    fn finalize_headers(&mut self) -> std::io::Result<()> {
        if self.finished {
            return Ok(());
        }
        self.finished = true;
        self.writer.flush()?;
        let riff_size = 36u32.saturating_add(self.data_bytes);
        self.writer.seek(SeekFrom::Start(4))?;
        self.writer.write_all(&riff_size.to_le_bytes())?;
        self.writer.seek(SeekFrom::Start(40))?;
        self.writer.write_all(&self.data_bytes.to_le_bytes())?;
        self.writer.flush()
    }

    pub fn finish(mut self) -> std::io::Result<()> {
        self.finalize_headers()
    }
}

impl Drop for WavWriter {
    fn drop(&mut self) {
        let _ = self.finalize_headers();
    }
}
