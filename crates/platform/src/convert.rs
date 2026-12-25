//! Pictures, sound and films into other formats, next to the originals, which stay as they are.
//!
//! The way Windows' transcoder is used comes from PixelPerch (MIT licence, Copyright (c) 2026 Rover1218,
//! https://github.com/Rover1218/PixelPerch); its licence is in `docs/LICENSE-PixelPerch`.
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Media::MediaProperties::{AudioEncodingQuality, MediaEncodingProfile, VideoEncodingQuality};
use windows::Media::Transcoding::MediaTranscoder;
use windows::Storage::StorageFile;
use windows::Win32::Foundation::E_FAIL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Picture,
    Sound,
    Film,
}
const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "bmp", "tif", "tiff", "gif", "webp", "heic"];
const SOUNDS: [&str; 7] = ["mp3", "m4a", "wav", "flac", "wma", "aac", "ogg"];
const FILMS: [&str; 8] = ["mp4", "mov", "mkv", "avi", "wmv", "webm", "m4v", "3gp"];

fn ending(path: &str) -> String {
    Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn kind(path: &str) -> Option<Kind> {
    let e = ending(path);
    let has = |l: &[&str]| l.contains(&e.as_str());
    if has(&PICTURES) {
        Some(Kind::Picture)
    } else if has(&SOUNDS) {
        Some(Kind::Sound)
    } else {
        has(&FILMS).then_some(Kind::Film)
    }
}
/// For a file dialog.
pub fn pattern() -> String {
    PICTURES.iter().chain(&SOUNDS).chain(&FILMS).map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";")
}
/// The endings a file can get.
pub fn offers(k: Kind) -> &'static [&'static str] {
    match k {
        Kind::Picture => &["png", "jpg", "bmp", "tiff"],
        Kind::Sound => &["mp3", "m4a", "wav", "flac"],
        Kind::Film => &["mp4", "mp3", "wav"],
    }
}

/// Makes a new file and says where it is. Slow.
pub fn convert(from: &str, to: &'static str) -> Result<PathBuf> {
    let (src, kind) = (Path::new(from), kind(from).ok_or(Error::from(E_FAIL))?);
    if !offers(kind).contains(&to) {
        return Err(E_FAIL.into());
    }
    let new = fresh(src, to)?;
    let done = if kind == Kind::Picture { picture(src, &new, to) } else { media(src, &new, to) };
    done.inspect_err(|_| {
        // Made by us a moment ago, and nothing useful is in it.
        let _ = std::fs::remove_file(&new);
    })?;
    Ok(new)
}
/// An empty file with a name nothing had yet: `a.png`, `a (2).png`…
fn fresh(src: &Path, to: &str) -> Result<PathBuf> {
    let stem = src.file_stem().unwrap_or_default().to_string_lossy();
    for n in 1..1000 {
        let p = src.with_file_name(if n == 1 { format!("{stem}.{to}") } else { format!("{stem} ({n}).{to}") });
        match std::fs::File::create_new(&p) {
            Ok(_) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    Err(E_FAIL.into())
}
fn picture(src: &Path, new: &Path, to: &str) -> Result<()> {
    let mut p = crate::image::upright(src)?;
    if matches!(to, "jpg" | "bmp") {
        // Nothing can be seen through these, so what is clear becomes white. The colours are premultiplied.
        for c in p.bgra.as_chunks_mut::<4>().0 {
            let gap = 255 - c[3];
            *c = [c[0].saturating_add(gap), c[1].saturating_add(gap), c[2].saturating_add(gap), 255];
        }
    }
    crate::image::save(new, &p, to)
}
fn media(src: &Path, new: &Path, to: &str) -> Result<()> {
    let open = |p: &Path| StorageFile::GetFileFromPathAsync(&HSTRING::from(p))?.join();
    let good = AudioEncodingQuality::High;
    let profile = match to {
        "mp3" => MediaEncodingProfile::CreateMp3(good),
        "m4a" => MediaEncodingProfile::CreateM4a(good),
        "flac" => MediaEncodingProfile::CreateFlac(good),
        "mp4" => MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Auto),
        _ => MediaEncodingProfile::CreateWav(good),
    }?;
    let ready = MediaTranscoder::new()?.PrepareFileTranscodeAsync(&open(src)?, &open(new)?, &profile)?.join()?;
    if !ready.CanTranscode()? {
        return Err(E_FAIL.into());
    }
    ready.TranscodeAsync()?.join()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn makes_new_files_and_leaves_nothing_broken() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let dir = std::env::temp_dir().join(format!("smooth-convert-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = |n: &str| dir.join(n).to_string_lossy().into_owned();
        // Half a second of a tone.
        let data: Vec<u8> = (0..22_050u32).flat_map(|i| (((i as f64 * 0.06).sin() * 8000.0) as i16).to_le_bytes()).collect();
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(44_100u32.to_le_bytes());
        wav.extend(88_200u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        std::fs::write(at("tone.wav"), wav).unwrap();
        for to in offers(Kind::Sound) {
            let p = convert(&at("tone.wav"), to).unwrap_or_else(|e| panic!("{to}: {e}"));
            assert!(std::fs::metadata(&p).unwrap().len() > 1000, "{to}");
        }
        // One clear and one red pixel.
        let px = crate::image::Pixels { w: 2, h: 1, bgra: vec![0, 0, 0, 0, 0, 0, 255, 255] };
        crate::image::save_png(&dir.join("dot.png"), &px).unwrap();
        for to in offers(Kind::Picture) {
            let p = convert(&at("dot.png"), to).unwrap_or_else(|e| panic!("{to}: {e}"));
            let back = crate::image::load(&p.to_string_lossy(), 0).unwrap();
            assert_eq!((back.w, back.h), (2, 1));
            if *to == "bmp" {
                assert_eq!(back.bgra, [255, 255, 255, 255, 0, 0, 255, 255]);
            }
        }
        std::fs::write(at("bad.mp3"), b"no sound here").unwrap();
        assert!(convert(&at("bad.mp3"), "wav").is_err() && !dir.join("bad.wav").exists());
        assert!(dir.join("dot (2).png").exists(), "the original is not written over");
        assert!(convert(&at("x.txt"), "png").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
