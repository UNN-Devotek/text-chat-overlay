use std::cell::RefCell;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use gtk::glib::{self, prelude::*};

use super::WM_CLASS;
use super::bus::{Bus, Object};
use crate::platform::WindowError;

pub const SERVICE: &str = "org.kde.KWin";
const SOURCE: &str = include_str!("kwin_fullscreen.js");
const SCRIPTING: &str = "org.kde.kwin.Scripting";
const CALL_LIMIT: Duration = Duration::from_secs(3);
const UNLOAD_POLL: Duration = Duration::from_millis(50);

static LOADS: AtomicU32 = AtomicU32::new(0);

struct Loaded {
    owner: String,
    name: String,
}

pub struct KwinScript {
    bus: Bus,
    folder: PathBuf,
    loaded: RefCell<Option<Loaded>>,
}

impl KwinScript {
    pub fn new(bus: Bus) -> Self {
        Self {
            bus,
            folder: glib::user_runtime_dir(),
            loaded: RefCell::new(None),
        }
    }

    /// False if the script unloaded itself, because KWin has no window constraints.
    pub fn load(&self) -> Result<bool, WindowError> {
        let owner = self.bus.owner(SERVICE, CALL_LIMIT)?;
        let existing = self.script_ids(&owner)?;
        let load = LOADS.fetch_add(1, Ordering::Relaxed);
        let name = format!("{WM_CLASS}-{}-{load}", std::process::id());
        let file = PrivateFile::create(self.folder.join(format!("{name}.js")), &source(&name))?;

        let arguments = Some((file.0.to_string_lossy().as_ref(), name.as_str()).to_variant());
        let (id,): (i32,) =
            self.bus
                .call(scripting(&owner), "loadScript", arguments, CALL_LIMIT)?;
        if id < 0 {
            return Err(WindowError::Denied);
        }
        self.loaded.replace(Some(Loaded {
            owner: owner.clone(),
            name,
        }));
        let started = if existing.contains(&id) {
            Err(WindowError::Denied)
        } else {
            let object = Object {
                owner: &owner,
                path: &format!("/Scripting/Script{id}"),
                interface: "org.kde.kwin.Script",
            };
            self.bus.call::<()>(object, "run", None, CALL_LIMIT)
        };
        drop(file);
        if let Err(error) = started {
            // The first failure is the one to report. A leftover script unloads itself.
            let _ = self.unload(Instant::now() + CALL_LIMIT);
            return Err(error);
        }
        // KWin deletes a script that unloads itself only after its next event loop turn.
        thread::sleep(UNLOAD_POLL);
        self.is_loaded()
    }

    pub fn is_loaded(&self) -> Result<bool, WindowError> {
        let loaded = self.loaded.borrow();
        let Some(Loaded { owner, name }) = loaded.as_ref() else {
            return Ok(false);
        };
        let arguments = Some((name.as_str(),).to_variant());
        let (is_loaded,) =
            self.bus
                .call(scripting(owner), "isScriptLoaded", arguments, CALL_LIMIT)?;
        Ok(is_loaded)
    }

    /// Returns after KWin removed the script. A KWin that is gone took the script with it.
    pub fn unload(&self, deadline: Instant) -> Result<(), WindowError> {
        match self.request_unload(deadline) {
            Ok(()) | Err(WindowError::NotFound) => {
                self.loaded.replace(None);
                Ok(())
            }
            error => error,
        }
    }

    fn request_unload(&self, deadline: Instant) -> Result<(), WindowError> {
        if let Some(Loaded { owner, name }) = self.loaded.borrow().as_ref() {
            let limit = deadline
                .saturating_duration_since(Instant::now())
                .min(CALL_LIMIT);
            let arguments = Some((name.as_str(),).to_variant());
            self.bus
                .call::<(bool,)>(scripting(owner), "unloadScript", arguments, limit)?;
        }
        while self.is_loaded()? {
            if Instant::now() >= deadline {
                return Err(WindowError::TimedOut);
            }
            thread::sleep(UNLOAD_POLL);
        }
        Ok(())
    }

    fn script_ids(&self, owner: &str) -> Result<Vec<i32>, WindowError> {
        let object = Object {
            interface: "org.freedesktop.DBus.Introspectable",
            ..scripting(owner)
        };
        let (xml,): (String,) = self.bus.call(object, "Introspect", None, CALL_LIMIT)?;
        Ok(xml
            .split("<node name=\"Script")
            .skip(1)
            .filter_map(|rest| rest.split('"').next()?.parse().ok())
            .collect())
    }
}

fn scripting(owner: &str) -> Object<'_> {
    Object {
        owner,
        path: "/Scripting",
        interface: SCRIPTING,
    }
}

fn source(name: &str) -> String {
    let pid = std::process::id();
    format!(
        "const overlayPid = {pid}\nconst overlayClass = '{WM_CLASS}'\nconst scriptName = '{name}'\n{SOURCE}"
    )
}

struct PrivateFile(PathBuf);

impl PrivateFile {
    fn create(path: PathBuf, content: &str) -> Result<Self, WindowError> {
        // A killed process with the same ID can leave a file behind.
        let _ = fs::remove_file(&path);
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(|_| WindowError::Denied)?;
        let created = Self(path);
        file.write_all(content.as_bytes())
            .map_err(|_| WindowError::Denied)?;
        Ok(created)
    }
}

impl Drop for PrivateFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
pub mod tests {
    use std::sync::{Arc, Mutex};

    use super::super::bus::tests::PrivateBus;
    use super::*;

    const INTERFACES: &str = r#"<node>
      <interface name="org.kde.kwin.Scripting">
        <method name="loadScript"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="i" direction="out"/></method>
        <method name="unloadScript"><arg type="s" direction="in"/><arg type="b" direction="out"/></method>
        <method name="isScriptLoaded"><arg type="s" direction="in"/><arg type="b" direction="out"/></method>
      </interface>
      <interface name="org.kde.kwin.Script"><method name="run"/></interface>
      <interface name="org.kde.KWin"><method name="reconfigure"/></interface>
    </node>"#;

    #[derive(Default)]
    pub struct Kwin {
        pub has_constraints: bool,
        pub reuses_ids: bool,
        pub calls: Vec<String>,
        pub scripts: Vec<String>,
        pub loads: i32,
        pub file: String,
        pub source: String,
    }

    impl Kwin {
        pub fn count(&self, method: &str) -> usize {
            self.calls.iter().filter(|call| *call == method).count()
        }
    }

    pub fn serve(bus: &mut PrivateBus, kwin: Kwin) -> Arc<Mutex<Kwin>> {
        let state = Arc::new(Mutex::new(kwin));
        let shared = state.clone();
        bus.serve(
            SERVICE,
            INTERFACES,
            &["/KWin", "/Scripting", "/Scripting/Script0"],
            Box::new(move |export, path, method, arguments| {
                let mut kwin = shared.lock().unwrap();
                kwin.calls.push(method.to_owned());
                Ok(match method {
                    "loadScript" => {
                        let (file, name) = arguments.get::<(String, String)>().unwrap();
                        kwin.source = fs::read_to_string(&file).unwrap();
                        kwin.file = file;
                        kwin.scripts.push(name);
                        if !kwin.reuses_ids {
                            kwin.loads += 1;
                            export(&format!("/Scripting/Script{}", kwin.loads));
                        }
                        Some((kwin.loads,).to_variant())
                    }
                    "run" => {
                        assert_eq!(path, format!("/Scripting/Script{}", kwin.loads));
                        if !kwin.has_constraints {
                            kwin.scripts.clear();
                        }
                        None
                    }
                    "reconfigure" => None,
                    _ => {
                        let (name,) = arguments.get::<(String,)>().unwrap();
                        let found = kwin.scripts.contains(&name);
                        if method == "unloadScript" {
                            kwin.scripts.retain(|script| *script != name);
                        }
                        Some((found,).to_variant())
                    }
                })
            }),
        );
        state
    }

    #[test]
    fn loads_the_script_from_a_file_that_it_removes() {
        let mut bus = PrivateBus::new();
        let options = Kwin {
            has_constraints: true,
            ..Kwin::default()
        };
        let kwin = serve(&mut bus, options);
        let script = KwinScript::new(bus.client());
        assert_eq!(script.load(), Ok(true));
        {
            let kwin = kwin.lock().unwrap();
            assert!(!std::path::Path::new(&kwin.file).exists());
            let pid = format!("overlayPid = {}", std::process::id());
            assert!(kwin.source.contains(&pid));
        }
        assert_eq!(script.unload(Instant::now() + CALL_LIMIT), Ok(()));
        assert!(kwin.lock().unwrap().scripts.is_empty());
    }

    #[test]
    fn refuses_a_script_id_whose_object_existed_before() {
        let mut bus = PrivateBus::new();
        let options = Kwin {
            has_constraints: true,
            reuses_ids: true,
            ..Kwin::default()
        };
        let kwin = serve(&mut bus, options);
        let script = KwinScript::new(bus.client());
        assert_eq!(script.load(), Err(WindowError::Denied));
        let kwin = kwin.lock().unwrap();
        assert_eq!(kwin.count("run"), 0);
        assert!(kwin.scripts.is_empty());
    }

    #[test]
    fn a_missing_kwin_is_never_started() {
        let bus = PrivateBus::new();
        let script = KwinScript::new(bus.client());
        assert_eq!(script.load(), Err(WindowError::NotFound));
        assert_eq!(script.unload(Instant::now() + CALL_LIMIT), Ok(()));
    }
}
