//! Importing files the library already has the content of (`importDuplicates`), and scanning a folder alone.
use super::*;
use serde_json::json;

struct Fixture {
    dir: std::path::PathBuf,
    s: Session,
}
impl Fixture {
    /// `a.png`, a copy of it `b.png` and `deep/c.png` in one folder, and a library on disk.
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("lc-import-dups-{}-{}", std::process::id(), lightcraft_preview::next_tick()));
        std::fs::create_dir_all(dir.join("in/deep")).unwrap();
        for (name, v) in [("a.png", 10u8), ("b.png", 10), ("deep/c.png", 90)] {
            let image = lightcraft_raster::Rgba8 { width: 8, height: 6, data: vec![[v, 81, 19, 255]; 48] };
            let bytes = lightcraft_codecs::encode_png(&lightcraft_codecs::EncodeImage::rgba8(&image), &Default::default()).unwrap();
            std::fs::write(dir.join("in").join(name), bytes).unwrap();
        }
        let mut s = Session::new().with_fs();
        s.open_library(dir.join("library"), false).unwrap();
        Self { dir, s }
    }
    fn input(&self) -> String {
        self.dir.join("in").to_string_lossy().into_owned()
    }
    fn import(&mut self, params: serde_json::Value) -> (usize, usize) {
        let mut p = params;
        p["paths"] = json!([self.input()]);
        let r = self.s.execute("library.import", &p).unwrap();
        (r["imported"].as_array().map_or(0, Vec::len), r["duplicates"].as_array().map_or(0, Vec::len))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Files with the same content come in once, unless duplicates are asked for: then each is a photo of its own, whose
/// identity no other photo shares.
#[test]
fn duplicates_are_imported_only_when_asked_for() {
    let mut f = Fixture::new();
    assert_eq!(f.import(json!({"mode": "copy"})), (2, 1));
    assert_eq!(f.import(json!({"mode": "copy"})), (0, 3));
    assert_eq!(f.import(json!({"mode": "copy", "importDuplicates": true})), (3, 0));
    let hashes: std::collections::HashSet<_> = f.s.catalog.photos().filter_map(|p| p.content_hash.clone()).collect();
    assert_eq!((f.s.catalog.photos().count(), hashes.len()), (5, 5));
}

/// A file the library references where it is never becomes a second photo of the same file.
#[test]
fn a_file_already_referenced_is_never_added_twice() {
    let mut f = Fixture::new();
    assert_eq!(f.import(json!({"mode": "add", "importDuplicates": true})), (3, 0));
    assert_eq!(f.import(json!({"mode": "add", "importDuplicates": true})), (0, 3));
}

/// A shallow scan lists the photos of the folder itself.
#[test]
fn a_shallow_scan_stays_out_of_subfolders() {
    let mut f = Fixture::new();
    let paths = vec![f.input()];
    let names = |out: ScanOutput| {
        let mut names: Vec<String> = out.candidates.into_iter().map(|c| c.name).collect();
        names.sort();
        names
    };
    let (input, _) = ScanInput::new(&mut f.s, &paths);
    assert_eq!(names(scan_shallow(input, &paths, &ScanProgress::default())), ["a.png", "b.png"]);
    let (input, paths) = ScanInput::new(&mut f.s, &paths);
    assert_eq!(names(scan_with(input, &paths, &ScanProgress::default())), ["a.png", "b.png", "c.png"]);
}

/// `link/..` is the folder above where the link leads, not the one the link is in: the photo there is another one.
#[cfg(unix)]
#[test]
fn a_shallow_listing_keeps_a_photo_named_through_a_link() {
    let dir = std::env::temp_dir().join(format!("lc-import-shallow-link-{}-{}", std::process::id(), lightcraft_preview::next_tick()));
    std::fs::create_dir_all(dir.join("here")).unwrap();
    std::fs::create_dir_all(dir.join("there/deep")).unwrap();
    std::fs::write(dir.join("here/a.png"), b"x").unwrap();
    std::fs::write(dir.join("there/a.png"), b"y").unwrap();
    std::os::unix::fs::symlink(dir.join("there/deep"), dir.join("here/link")).unwrap();
    let paths = [dir.join("here"), dir.join("here/link/../a.png")].map(|p| p.to_string_lossy().into_owned());
    let found = files::expand_shallow(&paths, None, crate::walk::Limits::default());
    assert_eq!(found.files.len(), 2, "{found:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file named beside its folder is looked at once, also when the two paths are written differently, and a folder with
/// more entries than the limit says it was cut short.
#[test]
fn a_shallow_listing_counts_files_once_and_says_when_it_stopped() {
    let dir = std::env::temp_dir().join(format!("lc-import-shallow-list-{}-{}", std::process::id(), lightcraft_preview::next_tick()));
    std::fs::create_dir_all(dir.join("deep")).unwrap();
    for name in ["a.png", "b.png", "notes.txt", "deep/c.png"] {
        std::fs::write(dir.join(name), b"x").unwrap();
    }
    let folder = dir.to_string_lossy().into_owned();
    let paths = [dir.join("deep/../a.png").to_string_lossy().into_owned(), folder.clone()];
    let limits = crate::walk::Limits::default();
    let found = files::expand_shallow(&paths, None, limits);
    assert_eq!((found.files.len(), found.unsupported, found.truncated), (2, 1, false), "{found:?}");
    let found = files::expand_shallow(&[folder], None, crate::walk::Limits { max_entries: 1, ..limits });
    assert!(found.truncated && found.files.len() < 2, "{found:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
