//! Streaming peak extraction for generated PCM WAV files.

use std::{
    fs::{self, File},
    io::{BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use timbre_application::{WaveformReadError, WaveformReaderPort};

#[derive(Debug, Default)]
pub struct PcmWavPeakReader;

impl WaveformReaderPort for PcmWavPeakReader {
    fn read_peaks(&self, wav_path: &Path, buckets: u32) -> Result<Vec<f32>, WaveformReadError> {
        read_pcm_wav_peaks(wav_path, buckets)
    }
}

/// Disk-backed waveform reader that invalidates entries when source metadata changes.
pub struct CachedWavPeakReader {
    reader: Arc<dyn WaveformReaderPort>,
    cache_directory: PathBuf,
    access_lock: Mutex<()>,
}

impl std::fmt::Debug for CachedWavPeakReader {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CachedWavPeakReader")
            .field("cache_directory", &self.cache_directory)
            .finish_non_exhaustive()
    }
}

impl CachedWavPeakReader {
    #[must_use]
    pub fn new(reader: Arc<dyn WaveformReaderPort>, cache_directory: impl Into<PathBuf>) -> Self {
        Self {
            reader,
            cache_directory: cache_directory.into(),
            access_lock: Mutex::new(()),
        }
    }

    #[must_use]
    pub fn cache_directory(&self) -> &Path {
        &self.cache_directory
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SourceFingerprint {
    canonical_path: PathBuf,
    length: u64,
    modified_unix_nanos: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PeakCacheEntry {
    fingerprint: SourceFingerprint,
    buckets: u32,
    peaks: Vec<f32>,
}

impl WaveformReaderPort for CachedWavPeakReader {
    fn read_peaks(&self, wav_path: &Path, buckets: u32) -> Result<Vec<f32>, WaveformReadError> {
        let _guard = self
            .access_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = source_fingerprint(wav_path)?;
        let cache_path = peak_cache_path(&self.cache_directory, &before.canonical_path, buckets);
        if let Some(peaks) = read_cached_peaks(&cache_path, &before, buckets) {
            return Ok(peaks);
        }

        let peaks = self.reader.read_peaks(wav_path, buckets)?;
        let after = source_fingerprint(wav_path)?;
        if before == after {
            write_cached_peaks(&cache_path, &after, buckets, &peaks);
        }
        Ok(peaks)
    }
}

fn source_fingerprint(wav_path: &Path) -> Result<SourceFingerprint, WaveformReadError> {
    let canonical_path = fs::canonicalize(wav_path).map_err(|error| {
        WaveformReadError::Io(format!("resolve WAV {}: {error}", wav_path.display()))
    })?;
    let metadata = fs::metadata(&canonical_path).map_err(|error| {
        WaveformReadError::Io(format!("inspect WAV {}: {error}", canonical_path.display()))
    })?;
    let modified_unix_nanos = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .and_then(|duration| u64::try_from(duration.as_nanos()).ok())
        .unwrap_or(0);
    Ok(SourceFingerprint {
        canonical_path,
        length: metadata.len(),
        modified_unix_nanos,
    })
}

fn peak_cache_path(cache_directory: &Path, canonical_path: &Path, buckets: u32) -> PathBuf {
    let mut hash = Sha256::new();
    hash.update(canonical_path.to_string_lossy().as_bytes());
    hash.update([0]);
    hash.update(buckets.to_le_bytes());
    cache_directory.join(format!("{}.json", lower_hex(&hash.finalize())))
}

fn read_cached_peaks(
    cache_path: &Path,
    fingerprint: &SourceFingerprint,
    buckets: u32,
) -> Option<Vec<f32>> {
    let entry: PeakCacheEntry = serde_json::from_slice(&fs::read(cache_path).ok()?).ok()?;
    (entry.fingerprint == *fingerprint
        && entry.buckets == buckets
        && !entry.peaks.is_empty()
        && entry
            .peaks
            .iter()
            .all(|peak| peak.is_finite() && (0.0..=1.0).contains(peak)))
    .then_some(entry.peaks)
}

fn write_cached_peaks(
    cache_path: &Path,
    fingerprint: &SourceFingerprint,
    buckets: u32,
    peaks: &[f32],
) {
    let Some(parent) = cache_path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let entry = PeakCacheEntry {
        fingerprint: fingerprint.clone(),
        buckets,
        peaks: peaks.to_vec(),
    };
    if let Ok(bytes) = serde_json::to_vec(&entry) {
        let _ = fs::write(cache_path, bytes);
    }
}

fn lower_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(char::from(DIGITS[usize::from(byte >> 4)]));
        encoded.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    encoded
}

#[derive(Debug, Clone, Copy)]
struct WavFormat {
    channels: u16,
    block_align: u16,
    bits_per_sample: u16,
}

fn read_pcm_wav_peaks(wav_path: &Path, buckets: u32) -> Result<Vec<f32>, WaveformReadError> {
    let file = File::open(wav_path).map_err(|error| {
        WaveformReadError::Io(format!("open WAV {}: {error}", wav_path.display()))
    })?;
    let mut reader = BufReader::new(file);
    let mut riff_header = [0_u8; 12];
    reader.read_exact(&mut riff_header).map_err(invalid_read)?;
    if &riff_header[0..4] != b"RIFF" || &riff_header[8..12] != b"WAVE" {
        return Err(WaveformReadError::InvalidWav(
            "generated audio is not a RIFF/WAVE file".to_owned(),
        ));
    }

    let mut format = None;
    let mut data = None;
    loop {
        let mut chunk_header = [0_u8; 8];
        match reader.read_exact(&mut chunk_header) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(error) => return Err(invalid_read(error)),
        }
        let chunk_size = u32::from_le_bytes(
            chunk_header[4..8]
                .try_into()
                .map_err(|_| invalid_wav("invalid chunk size"))?,
        );
        let chunk_start = reader.stream_position().map_err(io_read)?;
        match &chunk_header[0..4] {
            b"fmt " => format = Some(read_format(&mut reader, chunk_size)?),
            b"data" => data = Some((chunk_start, chunk_size)),
            _ => {}
        }
        let padded_size = u64::from(chunk_size) + u64::from(chunk_size % 2);
        reader
            .seek(SeekFrom::Start(chunk_start + padded_size))
            .map_err(io_read)?;
        if format.is_some() && data.is_some() {
            break;
        }
    }

    let format = format.ok_or_else(|| invalid_wav("WAV fmt chunk is missing"))?;
    let (data_offset, data_size) = data.ok_or_else(|| invalid_wav("WAV data chunk is missing"))?;
    let bytes_per_sample = usize::from(format.bits_per_sample / 8);
    let expected_align = usize::from(format.channels) * bytes_per_sample;
    if usize::from(format.block_align) != expected_align || expected_align == 0 {
        return Err(invalid_wav("WAV block alignment is inconsistent"));
    }
    let total_frames = u64::from(data_size) / u64::from(format.block_align);
    if total_frames == 0 {
        return Err(invalid_wav("WAV data contains no audio frames"));
    }
    let peak_count = u64::from(buckets).min(total_frames);
    let frames_per_peak = total_frames.div_ceil(peak_count);
    let mut peaks = vec![
        0.0_f32;
        usize::try_from(peak_count).map_err(|_| {
            WaveformReadError::InvalidWav("WAV frame count exceeds this platform".to_owned())
        })?
    ];
    let mut frame = vec![0_u8; usize::from(format.block_align)];
    reader.seek(SeekFrom::Start(data_offset)).map_err(io_read)?;

    for frame_index in 0..total_frames {
        reader.read_exact(&mut frame).map_err(invalid_read)?;
        let bucket_index = usize::try_from(frame_index / frames_per_peak)
            .unwrap_or(peaks.len().saturating_sub(1))
            .min(peaks.len().saturating_sub(1));
        let mut frame_peak = 0.0_f32;
        for channel in 0..usize::from(format.channels) {
            let offset = channel * bytes_per_sample;
            frame_peak = frame_peak.max(decode_sample(
                &frame[offset..offset + bytes_per_sample],
                format.bits_per_sample,
            )?);
        }
        peaks[bucket_index] = peaks[bucket_index].max(frame_peak);
    }
    Ok(peaks)
}

fn read_format(
    reader: &mut BufReader<File>,
    chunk_size: u32,
) -> Result<WavFormat, WaveformReadError> {
    if chunk_size < 16 {
        return Err(invalid_wav("WAV fmt chunk is too short"));
    }
    let mut format = [0_u8; 16];
    reader.read_exact(&mut format).map_err(invalid_read)?;
    let audio_format = u16::from_le_bytes([format[0], format[1]]);
    let channels = u16::from_le_bytes([format[2], format[3]]);
    let block_align = u16::from_le_bytes([format[12], format[13]]);
    let bits_per_sample = u16::from_le_bytes([format[14], format[15]]);
    if audio_format != 1 || channels == 0 || !matches!(bits_per_sample, 16 | 24 | 32) {
        return Err(WaveformReadError::UnsupportedWav(format!(
            "waveform extraction supports PCM16/24/32 only; got format {audio_format}, {channels} channels, {bits_per_sample} bits"
        )));
    }
    Ok(WavFormat {
        channels,
        block_align,
        bits_per_sample,
    })
}

fn decode_sample(bytes: &[u8], bits_per_sample: u16) -> Result<f32, WaveformReadError> {
    let (sample, denominator) = match bits_per_sample {
        16 => (
            i32::from(i16::from_le_bytes([bytes[0], bytes[1]])),
            32_768.0_f32,
        ),
        24 => {
            let unsigned =
                i32::from(bytes[0]) | (i32::from(bytes[1]) << 8) | (i32::from(bytes[2]) << 16);
            let signed = if unsigned & 0x80_0000 != 0 {
                unsigned | !0xff_ffff
            } else {
                unsigned
            };
            (signed, 8_388_608.0_f32)
        }
        32 => (
            i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            2_147_483_648.0_f32,
        ),
        _ => return Err(invalid_wav("unsupported PCM sample width")),
    };
    Ok(((sample as f32) / denominator).abs().min(1.0))
}

fn invalid_read(error: std::io::Error) -> WaveformReadError {
    WaveformReadError::InvalidWav(format!("read WAV data: {error}"))
}

fn io_read(error: std::io::Error) -> WaveformReadError {
    WaveformReadError::Io(format!("seek WAV data: {error}"))
}

fn invalid_wav(message: &str) -> WaveformReadError {
    WaveformReadError::InvalidWav(message.to_owned())
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::Path,
        sync::{
            Arc,
            atomic::{AtomicU64, Ordering},
        },
    };

    use timbre_application::{WaveformReadError, WaveformReaderPort};

    use super::{CachedWavPeakReader, PcmWavPeakReader};

    static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

    #[test]
    fn extracts_normalized_peaks_from_stereo_pcm24() {
        let path = std::env::temp_dir().join(format!(
            "timbre-waveform-{}-{}.wav",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        let samples = [
            [0_i32, 0_i32],
            [4_194_304, -2_097_152],
            [-8_388_608, 0],
            [1_048_576, -1_048_576],
        ];
        fs::write(&path, pcm24_wav(&samples)).expect("write fixture");

        let peaks = PcmWavPeakReader
            .read_peaks(&path, 2)
            .expect("extract peaks");
        let _ = fs::remove_file(&path);

        assert_eq!(peaks.len(), 2);
        assert!((peaks[0] - 0.5).abs() < 0.000_001);
        assert!((peaks[1] - 1.0).abs() < 0.000_001);
    }

    #[derive(Default)]
    struct CountingReader {
        calls: AtomicU64,
    }

    impl WaveformReaderPort for CountingReader {
        fn read_peaks(
            &self,
            _wav_path: &Path,
            _buckets: u32,
        ) -> Result<Vec<f32>, WaveformReadError> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            Ok(vec![call as f32 / 10.0])
        }
    }

    #[test]
    fn peak_cache_miss_delegates_and_persists_an_entry() {
        let (directory, wav_path) = cache_fixture("miss");
        let reader = Arc::new(CountingReader::default());
        let cached = CachedWavPeakReader::new(reader.clone(), directory.join("cache"));

        assert_eq!(cached.read_peaks(&wav_path, 64).expect("peaks"), [0.1]);
        assert_eq!(reader.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            fs::read_dir(cached.cache_directory())
                .expect("cache directory")
                .count(),
            1
        );
        fs::remove_dir_all(directory).expect("remove cache fixture");
    }

    #[test]
    fn peak_cache_hit_does_not_recompute() {
        let (directory, wav_path) = cache_fixture("hit");
        let reader = Arc::new(CountingReader::default());
        let cached = CachedWavPeakReader::new(reader.clone(), directory.join("cache"));

        let first = cached.read_peaks(&wav_path, 64).expect("first peaks");
        let second = cached.read_peaks(&wav_path, 64).expect("cached peaks");
        assert_eq!(second, first);
        assert_eq!(reader.calls.load(Ordering::SeqCst), 1);
        fs::remove_dir_all(directory).expect("remove cache fixture");
    }

    #[test]
    fn peak_cache_invalidates_when_source_metadata_changes() {
        let (directory, wav_path) = cache_fixture("invalidate");
        let reader = Arc::new(CountingReader::default());
        let cached = CachedWavPeakReader::new(reader.clone(), directory.join("cache"));

        assert_eq!(
            cached.read_peaks(&wav_path, 64).expect("first peaks"),
            [0.1]
        );
        fs::write(&wav_path, b"changed source length").expect("change source");
        assert_eq!(
            cached.read_peaks(&wav_path, 64).expect("fresh peaks"),
            [0.2]
        );
        assert_eq!(reader.calls.load(Ordering::SeqCst), 2);
        fs::remove_dir_all(directory).expect("remove cache fixture");
    }

    fn cache_fixture(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let directory = std::env::temp_dir().join(format!(
            "timbre-peak-cache-{name}-{}-{}",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).expect("fixture directory");
        let wav_path = directory.join("source.wav");
        fs::write(&wav_path, b"source").expect("fixture source");
        (directory, wav_path)
    }

    fn pcm24_wav(samples: &[[i32; 2]]) -> Vec<u8> {
        let data_size = u32::try_from(samples.len() * 6).expect("fixture data size");
        let mut wav = Vec::with_capacity(44 + data_size as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_size).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&48_000_u32.to_le_bytes());
        wav.extend_from_slice(&(48_000_u32 * 6).to_le_bytes());
        wav.extend_from_slice(&6_u16.to_le_bytes());
        wav.extend_from_slice(&24_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_size.to_le_bytes());
        for frame in samples {
            for sample in frame {
                let bytes = sample.to_le_bytes();
                wav.extend_from_slice(&bytes[..3]);
            }
        }
        wav
    }
}
