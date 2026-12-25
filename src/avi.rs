// avi export tool for tas!
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

struct IndexEntry {
    id: [u8; 4],
    flags: u32,
    offset: u32,
    size: u32,
}

pub struct AviWriter {
    writer: BufWriter<File>,
    width: u32,
    height: u32,
    video_frames: u32,
    audio_samples_frames: u32,
    avih_total_frames_pos: u64,
    vids_length_pos: u64,
    auds_length_pos: u64,
    movi_size_pos: u64,
    movi_data_start: u64,
    index: Vec<IndexEntry>,
}

impl AviWriter {
    pub fn create(
        path: &Path,
        width: u32,
        height: u32,
        fps_num: u32,
        fps_den: u32,
        sample_rate: u32,
    ) -> std::io::Result<Self> {
        let file = File::create(path)?;
        let mut w = BufWriter::new(file);

        w.write_all(b"RIFF")?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(b"AVI ")?;

        w.write_all(b"LIST")?;
        let hdrl_size_pos = w.stream_position()?;
        w.write_all(&0u32.to_le_bytes())?;
        let hdrl_start = w.stream_position()?;
        w.write_all(b"hdrl")?;

        w.write_all(b"avih")?;
        w.write_all(&56u32.to_le_bytes())?;
        let us_per_frame = ((fps_den as u64 * 1_000_000) / fps_num.max(1) as u64) as u32;
        let stride = ((width * 3 + 3) & !3) * height;
        let max_bytes_per_sec = stride * (fps_num / fps_den.max(1)).max(1) + sample_rate * 4;
        w.write_all(&us_per_frame.to_le_bytes())?;
        w.write_all(&max_bytes_per_sec.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0x10u32.to_le_bytes())?;
        let avih_total_frames_pos = w.stream_position()?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&2u32.to_le_bytes())?;
        w.write_all(&stride.to_le_bytes())?;
        w.write_all(&width.to_le_bytes())?;
        w.write_all(&height.to_le_bytes())?;
        w.write_all(&[0u8; 16])?;

        w.write_all(b"LIST")?;
        let strl_v_size_pos = w.stream_position()?;
        w.write_all(&0u32.to_le_bytes())?;
        let strl_v_start = w.stream_position()?;
        w.write_all(b"strl")?;

        w.write_all(b"strh")?;
        w.write_all(&56u32.to_le_bytes())?;
        w.write_all(b"vids")?;
        w.write_all(b"DIB ")?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&fps_den.to_le_bytes())?;
        w.write_all(&fps_num.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        let vids_length_pos = w.stream_position()?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&stride.to_le_bytes())?;
        w.write_all(&0xFFFF_FFFFu32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0u16.to_le_bytes())?;
        w.write_all(&0u16.to_le_bytes())?;
        w.write_all(&(width as u16).to_le_bytes())?;
        w.write_all(&(height as u16).to_le_bytes())?;

        w.write_all(b"strf")?;
        w.write_all(&40u32.to_le_bytes())?;
        w.write_all(&40u32.to_le_bytes())?;
        w.write_all(&(width as i32).to_le_bytes())?;
        w.write_all(&(height as i32).to_le_bytes())?;
        w.write_all(&1u16.to_le_bytes())?;
        w.write_all(&24u16.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&stride.to_le_bytes())?;
        w.write_all(&0i32.to_le_bytes())?;
        w.write_all(&0i32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;

        let strl_v_end = w.stream_position()?;
        w.seek(SeekFrom::Start(strl_v_size_pos))?;
        w.write_all(&((strl_v_end - strl_v_start) as u32).to_le_bytes())?;
        w.seek(SeekFrom::Start(strl_v_end))?;

        w.write_all(b"LIST")?;
        let strl_a_size_pos = w.stream_position()?;
        w.write_all(&0u32.to_le_bytes())?;
        let strl_a_start = w.stream_position()?;
        w.write_all(b"strl")?;

        w.write_all(b"strh")?;
        w.write_all(&56u32.to_le_bytes())?;
        w.write_all(b"auds")?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&1u32.to_le_bytes())?;
        w.write_all(&sample_rate.to_le_bytes())?;
        w.write_all(&0u32.to_le_bytes())?;
        let auds_length_pos = w.stream_position()?;
        w.write_all(&0u32.to_le_bytes())?;
        w.write_all(&(sample_rate * 4).to_le_bytes())?;
        w.write_all(&0xFFFF_FFFFu32.to_le_bytes())?;
        w.write_all(&4u32.to_le_bytes())?;
        w.write_all(&[0u8; 8])?;

        w.write_all(b"strf")?;
        w.write_all(&16u32.to_le_bytes())?;
        w.write_all(&1u16.to_le_bytes())?;
        w.write_all(&2u16.to_le_bytes())?;
        w.write_all(&sample_rate.to_le_bytes())?;
        w.write_all(&(sample_rate * 4).to_le_bytes())?;
        w.write_all(&4u16.to_le_bytes())?;
        w.write_all(&16u16.to_le_bytes())?;

        let strl_a_end = w.stream_position()?;
        w.seek(SeekFrom::Start(strl_a_size_pos))?;
        w.write_all(&((strl_a_end - strl_a_start) as u32).to_le_bytes())?;
        w.seek(SeekFrom::Start(strl_a_end))?;

        let hdrl_end = w.stream_position()?;
        w.seek(SeekFrom::Start(hdrl_size_pos))?;
        w.write_all(&((hdrl_end - hdrl_start) as u32).to_le_bytes())?;
        w.seek(SeekFrom::Start(hdrl_end))?;

        w.write_all(b"LIST")?;
        let movi_size_pos = w.stream_position()?;
        w.write_all(&0u32.to_le_bytes())?;
        let movi_data_start = w.stream_position()?;
        w.write_all(b"movi")?;

        Ok(Self {
            writer: w,
            width,
            height,
            video_frames: 0,
            audio_samples_frames: 0,
            avih_total_frames_pos,
            vids_length_pos,
            auds_length_pos,
            movi_size_pos,
            movi_data_start,
            index: Vec::new(),
        })
    }

    pub fn write_video_frame(&mut self, rgb: &[u8]) -> std::io::Result<()> {
        let row_bytes = (self.width as usize) * 3;
        let padded_row = (row_bytes + 3) & !3;
        let total_size = (padded_row * self.height as usize) as u32;
        let pos = self.writer.stream_position()?;
        let offset = (pos - self.movi_data_start) as u32;

        self.writer.write_all(b"00dc")?;
        self.writer.write_all(&total_size.to_le_bytes())?;
        let mut row_buf = vec![0u8; padded_row];
        for y in (0..self.height as usize).rev() {
            let src_off = y * row_bytes;
            for x in 0..self.width as usize {
                let p = src_off + x * 3;
                row_buf[x * 3] = rgb.get(p + 2).copied().unwrap_or(0);
                row_buf[x * 3 + 1] = rgb.get(p + 1).copied().unwrap_or(0);
                row_buf[x * 3 + 2] = rgb.get(p).copied().unwrap_or(0);
            }
            self.writer.write_all(&row_buf)?;
        }
        self.index.push(IndexEntry {
            id: *b"00dc",
            flags: 0x10,
            offset,
            size: total_size,
        });
        self.video_frames = self.video_frames.saturating_add(1);
        Ok(())
    }

    pub fn write_audio_samples(&mut self, samples: &[f32]) -> std::io::Result<()> {
        if samples.is_empty() {
            return Ok(());
        }
        let sample_frames = (samples.len() / 2) as u32;
        let total_size = sample_frames * 4;
        let pos = self.writer.stream_position()?;
        let offset = (pos - self.movi_data_start) as u32;

        self.writer.write_all(b"01wb")?;
        self.writer.write_all(&total_size.to_le_bytes())?;
        let mut buf = Vec::with_capacity(total_size as usize);
        for chunk in samples.chunks_exact(2) {
            let l = (chunk[0].clamp(-1.0, 1.0) * 32767.0) as i16;
            let r = (chunk[1].clamp(-1.0, 1.0) * 32767.0) as i16;
            buf.extend_from_slice(&l.to_le_bytes());
            buf.extend_from_slice(&r.to_le_bytes());
        }
        self.writer.write_all(&buf)?;
        self.index.push(IndexEntry {
            id: *b"01wb",
            flags: 0x10,
            offset,
            size: total_size,
        });
        self.audio_samples_frames = self.audio_samples_frames.saturating_add(sample_frames);
        Ok(())
    }

    pub fn finish(mut self) -> std::io::Result<()> {
        let movi_end = self.writer.stream_position()?;
        self.writer.write_all(b"idx1")?;
        let idx_size = (self.index.len() * 16) as u32;
        self.writer.write_all(&idx_size.to_le_bytes())?;
        for e in &self.index {
            self.writer.write_all(&e.id)?;
            self.writer.write_all(&e.flags.to_le_bytes())?;
            self.writer.write_all(&e.offset.to_le_bytes())?;
            self.writer.write_all(&e.size.to_le_bytes())?;
        }
        let file_end = self.writer.stream_position()?;

        self.writer.seek(SeekFrom::Start(4))?;
        self.writer
            .write_all(&((file_end - 8) as u32).to_le_bytes())?;
        self.writer.seek(SeekFrom::Start(self.movi_size_pos))?;
        self.writer
            .write_all(&((movi_end - self.movi_data_start) as u32).to_le_bytes())?;
        self.writer
            .seek(SeekFrom::Start(self.avih_total_frames_pos))?;
        self.writer.write_all(&self.video_frames.to_le_bytes())?;
        self.writer.seek(SeekFrom::Start(self.vids_length_pos))?;
        self.writer.write_all(&self.video_frames.to_le_bytes())?;
        self.writer.seek(SeekFrom::Start(self.auds_length_pos))?;
        self.writer
            .write_all(&self.audio_samples_frames.to_le_bytes())?;
        self.writer.flush()
    }
}
