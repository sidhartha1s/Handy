pub mod audio;
pub mod constants;
pub mod lang_id;
pub mod numbers;
pub mod text;
pub mod utils;
pub mod vad;

pub use audio::{
    list_output_devices, quiet_cut_points, read_wav_samples, save_wav_file, verify_wav_file,
    CaptureSink, CaptureVad, VadPolicy,
};
pub use lang_id::detect_output_language;
pub use numbers::spoken_numbers_to_digits;
pub use text::{
    apply_custom_words, needs_llm_cleanup, normalize_transcription_output, opens_with_correction,
    remove_filler_words, restore_misheard_sorry, OutputLanguageEvidence,
};
pub use utils::get_cpal_host;
pub use vad::{EarshotVad, SileroVad, VoiceActivityDetector};
