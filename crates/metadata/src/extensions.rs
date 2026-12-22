const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "ogg", "oga", "m4a", "m4b", "m4p", "aac", "opus", "wma", "aiff", "aif",
    "aifc", "ape", "wv", "mp4", "mka", "mid", "midi", "alac", "dsf", "dff", "ra", "rm", "ac3",
    "amr", "au", "caf", "tak", "tta", "mpc", "wavpack",
];

pub(crate) fn strip_audio_extension(input: &str) -> &str {
    let trimmed = input.trim_end();
    let Some(dot) = trimmed.rfind('.') else {
        return trimmed;
    };
    let extension = &trimmed[dot + 1..];
    if AUDIO_EXTENSIONS
        .iter()
        .any(|known| extension.eq_ignore_ascii_case(known))
    {
        &trimmed[..dot]
    } else {
        trimmed
    }
}
