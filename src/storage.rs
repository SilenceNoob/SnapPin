use crate::desktop::{MAX_PIXELS, MAX_SIDE, check_size};
use crate::i18n::{Language, tr};
use anyhow::{Context, Result, bail, ensure};
use image::{
    ExtendedColorType, ImageEncoder, ImageReader, Limits, RgbaImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufWriter, Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tempfile::NamedTempFile;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub include_pointer: bool,
    pub magnifier: bool,
    pub history: bool,
    pub light: bool,
    pub smart_select: bool,
    pub save_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::System,
            include_pointer: false,
            magnifier: true,
            history: true,
            light: false,
            smart_select: true,
            save_dir: None,
        }
    }
}

impl Settings {
    pub fn dir(&self) -> PathBuf {
        self.save_dir
            .clone()
            .or_else(|| std::env::var_os("SNAPPIN_SAVE_DIR").map(PathBuf::from))
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| {
                dirs::picture_dir()
                    .or_else(|| dirs::home_dir().map(|p| p.join("Pictures")))
                    .unwrap_or_else(|| PathBuf::from("Pictures"))
                    .join("SnapPin")
            })
    }
    fn path() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .context(tr::no_config_dir())?
            .join("snappin/settings.json"))
    }
    pub fn load() -> Result<Self> {
        let path = Self::path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }
    pub fn store(&self) -> Result<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        let mut f = NamedTempFile::new_in(path.parent().unwrap())?;
        f.write_all(&serde_json::to_vec_pretty(self)?)?;
        f.as_file().sync_all()?;
        f.persist(path)?;
        Ok(())
    }
}

pub type Pixels = Arc<RgbaImage>;

pub enum Work {
    Autostart(crate::autostart::Task),
    Shortcuts(crate::shortcuts::Task),
    Open(PathBuf),
    Paste { text_only: bool },
    Copy(Pixels),
    CopyText(String),
    Save(Pixels, PathBuf),
    Settings(Settings),
}

pub enum Done {
    Autostart(crate::autostart::Report),
    Shortcuts(Box<Result<crate::shortcuts::Report, String>>),
    Opened(Pixels),
    Text(String, bool),
    Copied,
    Saved(PathBuf),
    Configured,
}

pub const MAX_FILE: u64 = 128 * 1024 * 1024;

pub fn load(path: &Path) -> Result<Pixels> {
    let file = File::open(path).context(tr::open_failed())?;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= MAX_FILE,
        tr::choose_small_image()
    );
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    decode(&bytes)
}

pub fn decode(bytes: &[u8]) -> Result<Pixels> {
    ensure!(bytes.len() as u64 <= MAX_FILE, tr::image_too_large());
    let reader = || ImageReader::new(Cursor::new(bytes)).with_guessed_format();
    let (w, h) = reader()?.into_dimensions().context(tr::unknown_image())?;
    check_size(w, h)?;
    let mut image = reader()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_PIXELS * 8);
    image.limits(limits);
    Ok(Arc::new(
        image.decode().context(tr::decode_failed())?.into_rgba8(),
    ))
}

pub fn encode(image: &RgbaImage, dest: impl Write) -> Result<()> {
    PngEncoder::new_with_quality(dest, CompressionType::Fast, FilterType::Adaptive).write_image(
        image.as_raw(),
        image.width(),
        image.height(),
        ExtendedColorType::Rgba8,
    )?;
    Ok(())
}

pub fn save(img: &RgbaImage, dir: &Path) -> Result<PathBuf> {
    let stamp = chrono::Local::now()
        .format("SnapPin-%Y%m%d-%H%M%S-%3f")
        .to_string();
    save_named(img, dir, &stamp)
}

fn save_named(img: &RgbaImage, dir: &Path, stem: &str) -> Result<PathBuf> {
    fs::create_dir_all(dir).context(tr::create_dir_failed())?;
    // Publish only a complete PNG. The temporary file is private and on the
    // same filesystem as the destination, even when the destination is a mount.
    let mut tmp = NamedTempFile::new_in(dir).context(tr::create_file_failed())?;
    {
        let mut out = BufWriter::new(&mut tmp);
        encode(img, &mut out).context(tr::encode_failed())?;
        out.flush().context(tr::incomplete_write())?;
    }
    tmp.as_file().sync_all().context(tr::incomplete_write())?;
    for index in 0..1000 {
        let name = if index == 0 {
            format!("{stem}.png")
        } else {
            format!("{stem}-{index}.png")
        };
        let path = dir.join(name);
        match tmp.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(err) if err.error.kind() == std::io::ErrorKind::AlreadyExists => tmp = err.file,
            Err(err) => return Err(err.error).context(tr::save_failed()),
        }
    }
    bail!(tr::name_collision())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_round_trip_and_do_not_overwrite() {
        let tmp = tempfile::tempdir().unwrap();
        let mut im = RgbaImage::from_pixel(30, 12, image::Rgba([120, 20, 10, 199]));
        let a = save_named(&im, tmp.path(), "a").unwrap();
        im.put_pixel(0, 0, image::Rgba([0; 4]));
        let b = save_named(&im, tmp.path(), "a").unwrap();
        assert_ne!(a, b);
        assert_eq!(*load(&b).unwrap(), im);
        assert_eq!(load(&a).unwrap().get_pixel(0, 0).0, [120, 20, 10, 199]);
        assert!(decode(b"broken PNG").is_err());
    }
}
