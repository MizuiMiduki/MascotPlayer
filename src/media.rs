use serde::Serialize;
use std::borrow::Cow;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use wry::http::{Request, Response, StatusCode, header};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ExifInfo {
    pub camera: String,
    pub lens: String,
    pub specs: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct MediaItem {
    pub path: String,
    pub name: String,
    pub kind: MediaKind,
}

pub fn classify_extension(path: &Path) -> Option<MediaKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "bmp" | "webp" | "avif" | "gif" | "svg" | "tif" | "tiff" => {
            Some(MediaKind::Image)
        }
        "mp4" | "webm" | "mov" | "m4v" | "mkv" | "avi" | "wmv" | "ogv" => Some(MediaKind::Video),
        _ => None,
    }
}

pub fn try_create_item(path: &Path) -> Option<MediaItem> {
    if !path.is_file() {
        return None;
    }
    let kind = classify_extension(path)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    Some(MediaItem {
        path: path.to_string_lossy().to_string(),
        name,
        kind,
    })
}

pub fn enumerate_dir_media(dir: &Path) -> Vec<MediaItem> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort_by(|a, b| a.to_string_lossy().to_lowercase().cmp(&b.to_string_lossy().to_lowercase()));
    paths.iter().filter_map(|p| try_create_item(p)).collect()
}

pub fn collect_media_from_paths(paths: &[PathBuf]) -> (Vec<MediaItem>, usize) {
    if paths.len() == 1 {
        let single = &paths[0];
        if single.is_dir() {
            return (enumerate_dir_media(single), 0);
        }
        if single.is_file() {
            if let Some(parent) = single.parent() {
                let items = enumerate_dir_media(parent);
                let target = single.to_string_lossy();
                if let Some(idx) = items.iter().position(|i| i.path.eq_ignore_ascii_case(&target)) {
                    return (items, idx);
                }
            }
            if let Some(item) = try_create_item(single) {
                return (vec![item], 0);
            }
            return (Vec::new(), 0);
        }
    }

    let mut items = Vec::new();
    for p in paths {
        if p.is_dir() {
            items.extend(enumerate_dir_media(p));
        } else if let Some(item) = try_create_item(p) {
            items.push(item);
        }
    }
    (items, 0)
}

pub fn extract_exif(path_str: &str) -> ExifInfo {
    let path = Path::new(path_str);
    let Ok(file) = File::open(path) else {
        return ExifInfo::default();
    };
    let mut reader = BufReader::new(file);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut reader) else {
        return ExifInfo::default();
    };

    let get_str = |tag: exif::Tag| -> Option<String> {
        exif.get_field(tag, exif::In::PRIMARY)
            .map(|f| f.display_value().with_unit(&exif).to_string().trim_matches('"').trim().to_string())
            .filter(|s| !s.is_empty())
    };

    let make = get_str(exif::Tag::Make).unwrap_or_default();
    let model = get_str(exif::Tag::Model).unwrap_or_default();
    let camera = if !model.is_empty() && !make.is_empty() {
        if model.to_lowercase().starts_with(&make.to_lowercase()) {
            model
        } else {
            format!("{make} {model}")
        }
    } else if !model.is_empty() {
        model
    } else {
        make
    };

    let lens = get_str(exif::Tag::LensModel).unwrap_or_default();

    let mut parts = Vec::new();
    if let Some(fl) = get_str(exif::Tag::FocalLengthIn35mmFilm).or_else(|| get_str(exif::Tag::FocalLength)) {
        parts.push(fl);
    }
    if let Some(fnum) = get_str(exif::Tag::FNumber) {
        parts.push(fnum);
    }
    if let Some(exp) = get_str(exif::Tag::ExposureTime) {
        parts.push(exp);
    }
    if let Some(iso) = get_str(exif::Tag::PhotographicSensitivity) {
        parts.push(format!("ISO {iso}"));
    }

    let date = get_str(exif::Tag::DateTimeOriginal)
        .or_else(|| get_str(exif::Tag::DateTime))
        .map(|d| {
            d.split_whitespace()
                .next()
                .unwrap_or(&d)
                .replace(':', ".")
        })
        .unwrap_or_default();

    ExifInfo {
        camera,
        lens,
        specs: parts.join("  "),
        date,
    }
}

fn mime_type_for_path(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "tif" | "tiff" => "image/tiff",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "wmv" => "video/x-ms-wmv",
        "ogv" => "video/ogg",
        _ => "application/octet-stream",
    }
}

/// Serves local media files over `mascot://` with HTTP Range support for smooth video seeking.
pub fn handle_media_protocol(request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let uri = request.uri().to_string();
    let encoded_path = uri
        .split("path=")
        .nth(1)
        .unwrap_or("")
        .split('&')
        .next()
        .unwrap_or("");

    let decoded = percent_decode(encoded_path);
    let path = PathBuf::from(&decoded);

    if !path.is_file() {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Cow::Borrowed(&[][..]))
            .unwrap();
    }

    let Ok(mut file) = File::open(&path) else {
        return Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Cow::Borrowed(&[][..]))
            .unwrap();
    };

    let Ok(meta) = file.metadata() else {
        return Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Cow::Borrowed(&[][..]))
            .unwrap();
    };

    let total_len = meta.len();
    let mime = mime_type_for_path(&path);

    if let Some(range_val) = request.headers().get(header::RANGE).and_then(|v| v.to_str().ok())
        && let Some((start, end)) = parse_byte_range(range_val, total_len)
    {
        let chunk_len = (end - start + 1).min(4 * 1024 * 1024);
        let actual_end = start + chunk_len - 1;
        let mut buf = vec![0u8; chunk_len as usize];
        if file.seek(SeekFrom::Start(start)).is_ok() && file.read_exact(&mut buf).is_ok() {
            return Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_TYPE, mime)
                .header(header::ACCEPT_RANGES, "bytes")
                .header(
                    header::CONTENT_RANGE,
                    format!("bytes {start}-{actual_end}/{total_len}"),
                )
                .header(header::CONTENT_LENGTH, chunk_len.to_string())
                .body(Cow::Owned(buf))
                .unwrap();
        }
    }

    if total_len > 16 * 1024 * 1024 && mime.starts_with("video/") {
        let chunk_len = 2 * 1024 * 1024;
        let mut buf = vec![0u8; chunk_len];
        let n = file.read(&mut buf).unwrap_or(0);
        buf.truncate(n);
        return Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, mime)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(
                header::CONTENT_RANGE,
                format!("bytes 0-{}/{total_len}", n.saturating_sub(1)),
            )
            .header(header::CONTENT_LENGTH, n.to_string())
            .body(Cow::Owned(buf))
            .unwrap();
    }

    let mut buf = Vec::with_capacity(total_len as usize);
    let _ = file.read_to_end(&mut buf);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, buf.len().to_string())
        .body(Cow::Owned(buf))
        .unwrap()
}

fn parse_byte_range(header_val: &str, total_len: u64) -> Option<(u64, u64)> {
    if total_len == 0 {
        return None;
    }
    let range = header_val.strip_prefix("bytes=")?;
    let (start_s, end_s) = range.split_once('-')?;
    let start: u64 = start_s.trim().parse().ok()?;
    let end: u64 = if end_s.trim().is_empty() {
        total_len - 1
    } else {
        end_s.trim().parse::<u64>().ok()?.min(total_len - 1)
    };
    if start <= end && start < total_len {
        Some((start, end))
    } else {
        None
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
                && let Ok(val) = u8::from_str_radix(hex, 16)
            {
                out.push(val);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}
