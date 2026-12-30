pub mod attachments;
pub mod audio;
pub mod audio_processing;
pub mod filters;
pub mod hdr_metadata;
pub mod helpers;
pub mod nvenc;
pub mod subtitles;
pub mod vaapi;

pub use attachments::{
    build_attachments, build_mp4_cover_inputs, build_mp4_cover_maps, image_type,
};
pub use audio::{audio_quality_converter, build_audio, channels_for_layout, resolve_aac_profile};
pub use audio_processing::{build_audio_filter_chain, AudioFilterOptions};
pub use filters::{generate_filter_complex, generate_filters, FilterParams};
pub use hdr_metadata::{get_bit_depth, is_hdr_bit_depth, MasterDisplay};
pub use helpers::{
    generate_all, generate_color_details, hevc_tag_args, use_strict_interleave, GeneratedBase,
};
pub use nvenc::{can_use_cuda_pipeline, nvenc_advanced_args, uses_cq};
pub use subtitles::{
    apply_sdh_hi_cc_heuristics, build_subtitle, build_subtitle_with_outdex, SubtitleBuildResult,
};
pub use vaapi::{vaapi_level_args, vaapi_rate_control_args, vaapi_sw_format};
