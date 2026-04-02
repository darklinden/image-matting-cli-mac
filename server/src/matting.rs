#![allow(dead_code)]

use std::ffi::CString;
use std::path::PathBuf;

#[cfg(target_os = "macos")]
extern "C" {
    fn matting_process_image(
        input_path: *const std::os::raw::c_char,
        output_path: *const std::os::raw::c_char,
    ) -> i32;
}

#[derive(Debug, thiserror::Error)]
pub enum MattingError {
    #[error("Image could not be loaded: {0}")]
    LoadFailed(String),

    #[error("Vision request failed")]
    VisionRequestFailed,

    #[error("No foreground found in image")]
    NoForeground,

    #[error("Mask generation failed")]
    MaskFailed,

    #[error("Blend filter failed")]
    BlendFailed,

    #[error("Could not write output PNG")]
    WriteFailed,

    #[error("macOS 14.0 or later is required")]
    UnsupportedOs,

    #[error("Swift bridge returned unknown error code: {0}")]
    Unknown(i32),

    #[error("Invalid path string")]
    InvalidPath,

    #[error("Unsupported platform (macOS only)")]
    UnsupportedPlatform,
}

pub fn perform_matting(input_path: &str, output_path: &str) -> Result<PathBuf, MattingError> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (input_path, output_path);
        return Err(MattingError::UnsupportedPlatform);
    }

    #[cfg(target_os = "macos")]
    {
        let c_input = CString::new(input_path).map_err(|_| MattingError::InvalidPath)?;
        let c_output = CString::new(output_path).map_err(|_| MattingError::InvalidPath)?;

        let ret = unsafe { matting_process_image(c_input.as_ptr(), c_output.as_ptr()) };

        match ret {
            0 => Ok(PathBuf::from(output_path)),
            -1 => Err(MattingError::LoadFailed(input_path.to_string())),
            -2 => Err(MattingError::VisionRequestFailed),
            -3 => Err(MattingError::NoForeground),
            -4 => Err(MattingError::MaskFailed),
            -5 => Err(MattingError::BlendFailed),
            -6 => Err(MattingError::WriteFailed),
            -99 => Err(MattingError::UnsupportedOs),
            code => Err(MattingError::Unknown(code)),
        }
    }
}
