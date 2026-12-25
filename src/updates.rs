pub(crate) const RELEASES: &str = "https://github.com/riye-prog/sift/releases";

#[derive(Clone, Copy)]
pub(crate) enum Setting {
    Check,
    Download,
}

#[derive(Default)]
pub(crate) struct Updates {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    controller: Option<objc2::rc::Retained<objc2::runtime::AnyObject>>,
}

impl Updates {
    pub(crate) fn start() -> Self {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            Self { controller: mac::start() }
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        Self::default()
    }

    pub(crate) fn available(&self) -> bool {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            self.controller.is_some()
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        false
    }

    pub(crate) fn setting(&self, setting: Setting) -> Option<bool> {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            use objc2::{
                msg_send,
                runtime::{AnyObject, Bool},
            };
            let controller = self.controller.as_deref()?;
            // The controller owns the updater for its full lifetime, on the main thread.
            unsafe {
                let updater: Option<objc2::rc::Retained<AnyObject>> = msg_send![controller, updater];
                let updater = updater?;
                let value: Bool = match setting {
                    Setting::Check => msg_send![&*updater, automaticallyChecksForUpdates],
                    Setting::Download => msg_send![&*updater, automaticallyDownloadsUpdates],
                };
                Some(value.as_bool())
            }
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        {
            let _ = setting;
            None
        }
    }

    pub(crate) fn set(&self, setting: Setting, on: bool) {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        if let Some(controller) = self.controller.as_deref() {
            use objc2::{
                msg_send,
                runtime::{AnyObject, Bool},
            };
            unsafe {
                let updater: Option<objc2::rc::Retained<AnyObject>> = msg_send![controller, updater];
                let Some(updater) = updater else { return };
                let value = Bool::new(on);
                let _: () = match setting {
                    Setting::Check => msg_send![&*updater, setAutomaticallyChecksForUpdates: value],
                    Setting::Download => msg_send![&*updater, setAutomaticallyDownloadsUpdates: value],
                };
            }
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        let _ = (setting, on);
    }

    pub(crate) fn check(&self) {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        if let Some(controller) = &self.controller {
            use objc2::{msg_send, runtime::AnyObject};
            // The controller belongs to the UI thread; Sparkle accepts a nil action sender.
            unsafe {
                let _: () = msg_send![&**controller, checkForUpdates: std::ptr::null::<AnyObject>()];
            }
        }
    }
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
pub(crate) use mac::framework_path;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod mac {
    use objc2::{
        MainThreadMarker, msg_send,
        rc::{Allocated, Retained},
        runtime::{AnyClass, AnyObject, Bool},
    };
    use std::path::{Path, PathBuf};

    pub(crate) fn framework_path(executable: &Path) -> Option<PathBuf> {
        let macos = executable.parent()?;
        let contents = macos.parent()?;
        if !executable.is_absolute()
            || macos.file_name()? != "MacOS"
            || contents.file_name()? != "Contents"
            || contents.parent()?.extension()? != "app"
        {
            return None;
        }
        Some(contents.join("Frameworks/Sparkle.framework/Sparkle"))
    }

    pub(super) fn start() -> Option<Retained<AnyObject>> {
        let _main_thread = MainThreadMarker::new()?;
        let path = framework_path(&std::env::current_exe().ok()?)?;
        if !path.is_file() {
            return None;
        }
        // Load only the framework packaged next to our executable, not the system search path.
        // Objective-C classes and Sparkle callbacks cannot be unloaded during the process lifetime.
        let _library = unsafe { libloading::os::unix::Library::open(Some(path), libc::RTLD_NOW | libc::RTLD_LOCAL | libc::RTLD_NODELETE) }.ok()?;
        let class = AnyClass::get(c"SPUStandardUpdaterController")?;
        // Matches Sparkle 2's documented initializer; the standard driver handles consent and UI.
        let controller: Option<Retained<AnyObject>> = unsafe {
            let allocated: Allocated<AnyObject> = msg_send![class, alloc];
            let nil = std::ptr::null::<AnyObject>();
            msg_send![allocated, initWithStartingUpdater: Bool::YES, updaterDelegate: nil, userDriverDelegate: nil]
        };
        controller
    }
}
