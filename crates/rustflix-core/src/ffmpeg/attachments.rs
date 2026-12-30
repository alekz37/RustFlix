use std::path::{Path, PathBuf};

use crate::models::tracks::AttachmentTrack;

pub fn image_type(file: &Path) -> (&'static str, &'static str) {
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase());
    if ext.as_deref() == Some("png") {
        ("image/png", "png")
    } else {
        ("image/jpeg", "jpg")
    }
}

/// Build `-attach` arguments for Matroska cover art streams.
pub fn build_attachments(
    attachments: &[AttachmentTrack],
    mapped_attachment_count: usize,
) -> Vec<String> {
    let mut args = Vec::new();
    let mut attachment_index = mapped_attachment_count;

    for att in attachments {
        if att.attachment_type != "cover" {
            continue;
        }
        let Some(ref file_path) = att.file_path else {
            continue;
        };
        let (mime_type, ext_type) = image_type(file_path);
        let name = att.filename.as_deref().unwrap_or("cover");
        args.push("-attach".to_string());
        args.push(file_path.to_string_lossy().to_string());
        args.push(format!("-metadata:s:t:{attachment_index}"));
        args.push(format!("mimetype={mime_type}"));
        args.push(format!("-metadata:s:t:{attachment_index}"));
        args.push(format!("filename={name}.{ext_type}"));
        attachment_index += 1;
    }

    args
}

/// Build extra `-i` inputs for cover images targeting an MP4/M4V container.
pub fn build_mp4_cover_inputs(
    attachments: &[AttachmentTrack],
    output_side_start_time: Option<f64>,
) -> (Vec<String>, Vec<PathBuf>) {
    let mut inputs = Vec::new();
    let mut files = Vec::new();

    for att in attachments {
        if att.attachment_type != "cover" {
            continue;
        }
        let Some(ref file_path) = att.file_path else {
            continue;
        };
        if let Some(st) = output_side_start_time {
            if st > 0.0 {
                inputs.push("-itsoffset".to_string());
                inputs.push(format!("{st}"));
            }
        }
        inputs.push("-i".to_string());
        inputs.push(file_path.to_string_lossy().to_string());
        files.push(file_path.clone());
    }

    (inputs, files)
}

/// Map MP4 cover inputs as `attached_pic` streams while resetting `-tag:v:N 0`.
pub fn build_mp4_cover_maps(cover_count: usize, first_input_index: usize) -> Vec<String> {
    let mut args = Vec::new();
    for i in 0..cover_count {
        let out_index = i + 1;
        args.extend([
            "-map".to_string(),
            format!("{}:0", first_input_index + i),
            format!("-c:v:{out_index}"),
            "copy".to_string(),
            format!("-tag:v:{out_index}"),
            "0".to_string(),
            format!("-disposition:v:{out_index}"),
            "attached_pic".to_string(),
        ]);
    }
    args
}
