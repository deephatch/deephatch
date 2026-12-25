## Creation path

The demo, import and OTP entry points load `native-demo/tauri.conf.json`. Local Vault loads `native-live/tauri.conf.json`. Both supply the single deferred `main` window to `WebviewWindowBuilder::from_config` in `src-tauri/src/native_demo.rs`. Setting `contentProtected` there avoids a renderer command and a delay after first display.

The locked dependency sources show that Tauri 2.13.0 forwards the window configuration to its runtime. In `tauri-runtime-wry` 2.13.0, the builder passes `config.content_protected` through `content_protected` to Tao 0.38.0's `with_content_protection`.

## Platform limits

- macOS uses `NSWindowSharingType::None` during window creation in Tao's `platform_impl/macos/window_delegate.rs`. [Apple describes this setting as obsolete](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none). [ScreenCaptureKit can still record windows with that setting](https://www.electronjs.org/docs/latest/api/browser-window/#winsetcontentprotectionenable-macos-windows).
- Windows uses `SetWindowDisplayAffinity` with `WDA_EXCLUDEFROMCAPTURE` in Tao's `platform_impl/windows/window.rs`. Tao discards the return value. [Microsoft documents limited API coverage and exclusion support starting with Windows 10 version 2004](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity).
- Tao's `src/window.rs` marks Linux unsupported. This includes GNOME under X11 and Wayland.

The application cannot guarantee capture exclusion or infer whether a recording is in progress. Keep masking, explicit reveal, timeout and lock behavior unchanged. Configuration tests and dependency inspection establish only that protection is requested. No capture experiment or platform certification is implied.
