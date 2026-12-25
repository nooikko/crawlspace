//! File-kind classification by extension. Kinds drive treemap color.

pub const KIND_OTHER: u8 = 0;
pub const KIND_VIDEO: u8 = 1;
pub const KIND_IMAGE: u8 = 2;
pub const KIND_AUDIO: u8 = 3;
pub const KIND_ARCHIVE: u8 = 4;
pub const KIND_CODE: u8 = 5;
pub const KIND_DOCUMENT: u8 = 6;
pub const KIND_APP: u8 = 7;
pub const KIND_DATA: u8 = 8;

pub const KIND_NAMES: [&str; 9] = [
    "Other",
    "Video",
    "Images",
    "Audio",
    "Archives & disk images",
    "Code & text",
    "Documents",
    "Apps & libraries",
    "Data & databases",
];

pub fn classify(ext: &str) -> u8 {
    match ext {
        "mov" | "mp4" | "m4v" | "mkv" | "avi" | "webm" | "mts" | "m2ts" | "wmv" | "flv" | "mpg"
        | "mpeg" | "vob" | "ogv" | "3gp" | "braw" | "r3d" | "prores" | "insv" => KIND_VIDEO,
        "jpg" | "jpeg" | "png" | "gif" | "heic" | "heif" | "tif" | "tiff" | "webp" | "bmp"
        | "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" | "tga" | "psb" | "psd" | "svg"
        | "ico" | "icns" | "avif" | "jxl" | "exr" | "hdr" | "kra" | "xcf" | "afphoto" => {
            KIND_IMAGE
        }
        "mp3" | "m4a" | "m4b" | "m4p" | "aac" | "wav" | "aif" | "aiff" | "flac" | "ogg" | "opus" | "caf"
        | "alac" | "wma" | "mid" | "midi" | "logicx" | "band" | "aup3" => KIND_AUDIO,
        "zip" | "raw" | "gz" | "tgz" | "txz" | "tbz2" | "cab" | "vhd" | "vhdx" | "ova" | "bz2" | "xz" | "zst" | "7z" | "rar" | "tar" | "dmg" | "iso"
        | "img" | "pkg" | "mpkg" | "sparseimage" | "sparsebundle" | "xip" | "lz4" | "lzma"
        | "jar" | "war" | "whl" | "gem" | "crate" | "ipsw" | "vdi" | "vmdk" | "qcow2" | "raw2"
        | "asar" | "apk" | "ipa" | "xar" | "cpio" | "deb" | "rpm" | "bundle" => KIND_ARCHIVE,
        "rs" | "c" | "h" | "cc" | "cpp" | "hpp" | "m" | "mm" | "swift" | "js" | "mjs" | "cjs"
        | "ts" | "tsx" | "jsx" | "py" | "rb" | "go" | "java" | "kt" | "scala" | "cs" | "php"
        | "lua" | "sh" | "zsh" | "bash" | "fish" | "pl" | "r" | "sql" | "html" | "htm"
        | "css" | "scss" | "less" | "vue" | "svelte" | "md" | "txt" | "toml" | "yaml"
        | "yml" | "xml" | "ini" | "cfg" | "conf" | "map" | "d" | "rmeta" | "rlib" | "o"
        | "pyc" | "class" | "wasm" | "ll" | "bc" | "pch" | "pcm" | "swiftmodule"
        | "swiftdoc" | "swiftsourceinfo" | "tsbuildinfo" | "lock" | "patch" | "diff" => {
            KIND_CODE
        }
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pages" | "numbers"
        | "key" | "rtf" | "odt" | "ods" | "odp" | "epub" | "mobi" | "csv" | "tsv" | "eml"
        | "emlx" | "mbox" | "msg" | "ics" | "vcf" | "fig" | "sketch" | "ai" | "indd" => {
            KIND_DOCUMENT
        }
        "app" | "dylib" | "so" | "a" | "framework" | "kext" | "exe" | "dll" | "node"
        | "car" | "nib" | "storyboardc" | "metallib" | "mlmodel" | "mlmodelc" | "appex"
        | "xpc" | "plugin" | "dsym" | "pak" | "dat" | "bin" | "tbd" => KIND_APP,
        "db" | "sqlite" | "sqlite3" | "sqlite-wal" | "sqlite-shm" | "db-wal" | "db-shm"
        | "realm" | "json" | "jsonl" | "ndjson" | "log" | "plist" | "parquet" | "arrow"
        | "npy" | "npz" | "pt" | "pth" | "safetensors" | "gguf" | "ggml" | "onnx" | "ckpt"
        | "h5" | "hdf5" | "tfrecord" | "pb" | "ldb" | "sst" | "idx" | "pack" | "cache"
        | "blob" | "leveldb" | "store" | "storedata" | "ess" | "mdb" | "dict" => KIND_DATA,
        _ => KIND_OTHER,
    }
}

/// Directory names that are treated as opaque bundles (".app", ".framework", ...).
/// Everything inside counts as "Apps & libraries", so bundles that hold the
/// user's own files (photo libraries, video projects, ...) don't belong here.
pub fn is_package_dir(name: &str) -> bool {
    let Some(dot) = name.rfind('.') else { return false };
    if dot == 0 {
        return false;
    }
    matches!(
        &name[dot + 1..],
        "app" | "framework" | "bundle" | "plugin" | "kext" | "appex" | "xpc" | "xcarchive"
            | "dSYM" | "pkg" | "mlmodelc" | "saver" | "prefPane" | "qlgenerator"
    )
}

/// Lower-cased extension of a file name, if it looks like a real extension.
pub fn extension(name: &str, buf: &mut [u8; 16]) -> Option<usize> {
    let dot = name.rfind('.')?;
    if dot == 0 || dot + 1 >= name.len() {
        return None;
    }
    let ext = &name.as_bytes()[dot + 1..];
    if ext.len() > 15 || ext.contains(&b' ') {
        return None;
    }
    for (i, b) in ext.iter().enumerate() {
        buf[i] = b.to_ascii_lowercase();
    }
    Some(ext.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_libraries_are_not_apps() {
        assert!(is_package_dir("Safari.app"));
        for own in ["Photos Library.photoslibrary", "Trip.fcpbundle", "iMovie Library.imovielibrary", "Song.logicx", "Backup.sparsebundle"] {
            assert!(!is_package_dir(own), "{own}");
        }
    }
}
