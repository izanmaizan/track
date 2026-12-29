use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result};
use track_core::{Bounds, Item, to_pdf, to_png, to_svg};

use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Svg,
    Pdf,
}

pub struct Files {
    settings: PathBuf,
    canvas: PathBuf,
    pub assistant: PathBuf,
}

impl Files {
    pub fn new() -> Result<Self> {
        let dirs = directories::ProjectDirs::from("", "", "TRACK").context("no home folder")?;
        let dir = dirs.data_dir();
        fs::create_dir_all(dir).with_context(|| format!("could not create {}", dir.display()))?;
        Ok(Self {
            settings: dir.join("settings.toml"),
            canvas: dir.join("canvas.json"),
            assistant: dir.join("assistant.json"),
        })
    }

    pub fn load_settings(&self) -> Settings {
        load(&self.settings, |text| Ok(toml::from_str::<Settings>(text)?)).sanitized()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        write(&self.settings, toml::to_string_pretty(settings)?.as_bytes())
    }

    pub fn load_canvas(&self) -> Vec<Item> {
        load(&self.canvas, |text| Ok(serde_json::from_str(text)?))
    }

    pub fn folder(&self) -> PathBuf {
        self.canvas.parent().map_or_else(PathBuf::new, Path::to_path_buf)
    }

    pub fn canvas_path(&self) -> PathBuf {
        self.canvas.clone()
    }
}

pub fn save_canvas(path: &Path, items: &[Arc<Item>]) -> Result<()> {
    let items: Vec<&Item> = items.iter().map(|i| &**i).collect();
    write(path, &serde_json::to_vec(&items)?)
}

fn load<T: Default>(path: &Path, parse: impl Fn(&str) -> Result<T>) -> T {
    let result = match fs::read_to_string(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return T::default(),
        Err(e) => Err(e.into()),
        Ok(text) => parse(&text),
    };
    result.unwrap_or_else(|error| {
        let aside = path.with_extension("unreadable");
        tracing::error!("{}: {error:#}; keeping it as {}", path.display(), aside.display());
        if let Err(error) = fs::rename(path, &aside) {
            tracing::error!("could not set it aside: {error}");
        }
        T::default()
    })
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let partial = path.with_extension("partial");
    fs::write(&partial, bytes)
        .and_then(|()| fs::rename(&partial, path))
        .with_context(|| format!("could not write {}", path.display()))
}

pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let partial = path.with_extension("partial");
    let _ = fs::remove_file(&partial);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&partial)
        .and_then(|mut file| file.write_all(bytes))
        .and_then(|()| fs::rename(&partial, path))
        .with_context(|| format!("could not write {}", path.display()))
}

pub fn picture(items: &[Arc<Item>], view: Bounds, scale: f32, paper: &str) -> Result<Vec<u8>> {
    let Bounds { min, .. } = view;
    let paper = format!(
        r##"<rect x="{}" y="{}" width="100%" height="100%" fill="{paper}"/>"##,
        min.x, min.y
    );
    let svg = to_svg(items, view).replacen('>', &format!(">{paper}"), 1);
    Ok(to_png(&svg, scale, epaint_default_fonts::UBUNTU_LIGHT)?)
}

pub fn export(items: &[Arc<Item>], view: Bounds, scale: f32, format: Format) -> Result<PathBuf> {
    let dirs = directories::UserDirs::new().context("no home folder")?;
    let dir = dirs.picture_dir().unwrap_or(dirs.home_dir()).join("TRACK");
    fs::create_dir_all(&dir).with_context(|| format!("could not create {}", dir.display()))?;
    let bytes = render(items, view, scale, format)?;
    let extension = match format {
        Format::Png => "png",
        Format::Svg => "svg",
        Format::Pdf => "pdf",
    };
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let path = dir.join(format!("track-{stamp}.{extension}"));
    write(&path, &bytes)?;
    Ok(path)
}

fn render(items: &[Arc<Item>], view: Bounds, scale: f32, format: Format) -> Result<Vec<u8>> {
    let svg = to_svg(items, view);
    let font = epaint_default_fonts::UBUNTU_LIGHT;
    Ok(match format {
        Format::Svg => svg.into_bytes(),
        Format::Png => to_png(&svg, scale, font)?,
        Format::Pdf => to_pdf(&svg, font)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use track_core::{Kind, Point};

    fn text() -> Vec<Item> {
        let kind = Kind::Text { pos: Point::new(0.0, 0.0), text: "Hello".into(), size: 40.0 };
        vec![Item { kind, color: [0, 0, 0, 255], width: 1.0 }]
    }

    #[test]
    fn exported_text_has_ink() {
        let view = Bounds { min: Point::new(0.0, 0.0), max: Point::new(120.0, 60.0) };
        let render = |items: Vec<Item>| {
            let items: Vec<_> = items.into_iter().map(Arc::new).collect();
            render(&items, view, 1.0, Format::Png).unwrap()
        };
        let (with, without) = (render(text()).len(), render(Vec::new()).len());
        assert!(with > without + 200, "{with} bytes against {without}");
    }

    #[test]
    fn canvas_survives_a_round_trip_and_damage_is_set_aside() {
        let dir = std::env::temp_dir().join(format!("track-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let files = Files {
            settings: dir.join("s.toml"),
            canvas: dir.join("canvas.json"),
            assistant: dir.join("a.json"),
        };
        let items: Vec<_> = text().into_iter().map(Arc::new).collect();
        save_canvas(&files.canvas, &items).unwrap();
        assert_eq!(files.load_canvas(), text());
        fs::write(&files.canvas, "{ half a fi").unwrap();
        assert!(files.load_canvas().is_empty());
        assert_eq!(fs::read_to_string(dir.join("canvas.unreadable")).unwrap(), "{ half a fi");
        fs::remove_dir_all(&dir).unwrap();
    }
}
