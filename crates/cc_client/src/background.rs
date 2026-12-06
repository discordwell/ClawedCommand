//! Background mode for automated runs: the game never takes focus or pops a window.
//!
//! On macOS, winit calls `-[NSApplication activateIgnoringOtherApps:YES]` when the
//! app finishes launching, and Bevy exposes no setting to stop it, so every test
//! launch steals keyboard focus from whatever the operator is using. With
//! `CC_BACKGROUND=1` the game replaces that method with a no-op and forces the
//! accessory activation policy (no Dock icon) before the event loop starts, and
//! keeps its window hidden. Rendering and in-engine screenshots still work.

/// True when this process was launched for an automated run (`CC_BACKGROUND=1`).
pub fn requested() -> bool {
    std::env::var_os("CC_BACKGROUND").is_some_and(|v| v == "1")
}

/// Stop the app from activating itself. Call before `App::run`.
pub fn install() {
    #[cfg(target_os = "macos")]
    macos::install();
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
    use objc2::sel;
    use std::sync::OnceLock;

    type SetPolicyFn = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, isize) -> Bool;
    type ActivateFn = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, Bool);

    /// `NSApplicationActivationPolicyAccessory`: may show windows, never in the Dock.
    const ACCESSORY: isize = 1;

    static ORIGINAL_SET_POLICY: OnceLock<SetPolicyFn> = OnceLock::new();

    unsafe extern "C-unwind" fn activate_noop(_this: *mut AnyObject, _cmd: Sel, _flag: Bool) {}

    unsafe extern "C-unwind" fn set_policy_accessory(
        this: *mut AnyObject,
        cmd: Sel,
        _requested: isize,
    ) -> Bool {
        match ORIGINAL_SET_POLICY.get() {
            // SAFETY: `orig` is the method's original implementation, called with
            // the receiver and selector it was dispatched with.
            Some(orig) => unsafe { orig(this, cmd, ACCESSORY) },
            None => Bool::NO,
        }
    }

    pub fn install() {
        let Some(class) = AnyClass::get(c"NSApplication") else {
            return;
        };
        if let Some(method) = class.instance_method(sel!(activateIgnoringOtherApps:)) {
            // SAFETY: the replacement has the method's exact signature, (id, SEL, BOOL) -> void.
            unsafe {
                method.set_implementation(std::mem::transmute::<ActivateFn, Imp>(activate_noop));
            }
        }
        if let Some(method) = class.instance_method(sel!(setActivationPolicy:)) {
            // SAFETY: the replacement has the method's exact signature,
            // (id, SEL, NSInteger) -> BOOL, and the original is stored before any
            // call can reach the replacement (this runs on the main thread before
            // the event loop starts).
            unsafe {
                let original = method.set_implementation(std::mem::transmute::<SetPolicyFn, Imp>(
                    set_policy_accessory,
                ));
                let _ = ORIGINAL_SET_POLICY.set(std::mem::transmute::<Imp, SetPolicyFn>(original));
            }
        }
    }
}
