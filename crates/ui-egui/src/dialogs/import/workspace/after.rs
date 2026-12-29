//! What an import does once its photos are in the library: build their previews and eject the card they came from.

use serde_json::json;

use super::super::ImportDialog;
use crate::LightcraftApp;

/// What the import was asked to do at its end.
#[derive(Clone, Debug, Default)]
pub(in super::super) struct After {
    /// `standard` or `full` previews; "" = none.
    previews: String,
    smart: bool,
    /// The card to eject: its name and its mount point.
    eject: Option<(String, String)>,
}

/// A card being ejected on a worker thread: its name, and how it went.
pub(crate) type Ejecting = (String, std::sync::mpsc::Receiver<Result<(), String>>);

/// The card or mounted camera the sources are on, if they are on one.
pub(super) fn card_of(sources: &[String]) -> Option<lightcraft_engine::devices::Device> {
    // (never a camera that isn't a disk: there is no volume of its own to eject)
    lightcraft_engine::devices::devices()
        .into_iter()
        .find(|device| sources.iter().any(|s| super::source::on_device(std::path::Path::new(s), device)))
}

impl After {
    pub fn of(d: &ImportDialog) -> Self {
        After {
            previews: d.build_previews.clone(),
            smart: d.smart_previews,
            eject: d.eject.then(|| card_of(&d.sources)).flatten().map(|c| (c.name, c.root)),
        }
    }
    pub fn wants_ids(&self) -> bool {
        self.smart || !self.previews.is_empty()
    }
}

/// The import ended with `added` photos. `clean`: nothing was left behind, so the card is no longer needed.
pub(in super::super) fn run(app: &mut LightcraftApp, ctx: &egui::Context, after: &After, added: &[u64], clean: bool) {
    if !added.is_empty() {
        if matches!(after.previews.as_str(), "standard" | "full")
            && let Err(e) = app.run("library.buildPreviews", json!({"size": after.previews, "ids": added, "background": true, "queue": true}))
        {
            log::warn!("import: previews not built: {e}");
        }
        if after.smart
            && let Err(e) = app.run("library.smartPreviews", json!({"ids": added, "background": true, "queue": true}))
        {
            log::warn!("import: smart previews not built: {e}");
        }
    }
    let Some((name, root)) = &after.eject else { return };
    if !clean {
        app.toast_error(ctx, crate::i18n::tr_format!("“{name}” was not ejected: some of its photos were not imported", name = name));
        return;
    }
    eject(app, name.clone(), root.clone());
}

/// Eject the volume mounted at `root` on a worker thread: it first writes out what is still in memory, which takes a while.
pub(super) fn eject(app: &mut LightcraftApp, name: String, root: String) {
    let (tx, rx) = std::sync::mpsc::channel();
    let work = move || {
        let _ = tx.send(eject_volume(&root));
    };
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(work);
    #[cfg(target_arch = "wasm32")]
    work();
    app.ejecting = Some((name, rx));
}

/// Say how ejecting went, once it has (called every frame).
pub(in super::super) fn poll(app: &mut LightcraftApp, ctx: &egui::Context) {
    let Some((name, rx)) = &app.ejecting else { return };
    match rx.try_recv() {
        Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
        Err(std::sync::mpsc::TryRecvError::Disconnected) => app.ejecting = None,
        Ok(done) => {
            let name = name.clone();
            app.ejecting = None;
            match done {
                Ok(()) => app.toast(ctx, crate::i18n::tr_format!("“{name}” can be removed now", name = name)),
                Err(e) => app.toast_error(ctx, crate::i18n::tr_format!("“{name}” could not be ejected: {e}", name = name, e = e)),
            }
        }
    }
}

/// Whether this system lets the app eject a volume.
pub(super) const CAN_EJECT: bool = cfg!(any(target_os = "linux", target_os = "macos"));

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn run_tool(program: &str, args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned());
    }
    let said = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Err(if said.is_empty() { format!("{program}: {}", out.status) } else { said })
}

#[cfg(target_os = "macos")]
fn eject_volume(root: &str) -> Result<(), String> {
    run_tool("diskutil", &["eject", root]).map(|_| ())
}

/// The desktop's own way first (it powers the reader's slot down as the file manager does), then unmounting the
/// partition through the disk service, which needs no desktop.
#[cfg(target_os = "linux")]
fn eject_volume(root: &str) -> Result<(), String> {
    let first = match run_tool("gio", &["mount", "--eject", root]) {
        Ok(_) => return Ok(()),
        Err(e) => e,
    };
    // (`--mountpoint`: only a volume mounted exactly here, never the disk a plain folder is on)
    let partition = run_tool("findmnt", &["-n", "-o", "SOURCE", "--mountpoint", root]).map_err(|_| first)?;
    run_tool("udisksctl", &["unmount", "--no-user-interaction", "-b", &partition]).map(|_| ())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn eject_volume(_root: &str) -> Result<(), String> {
    Err("not supported on this system".into())
}
