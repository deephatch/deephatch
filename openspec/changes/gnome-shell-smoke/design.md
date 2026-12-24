## GNOME Shell coverage

On the hosted Ubuntu 24.04 runner, keep the existing bare WebKitGTK smoke first. Install GNOME Shell from the distribution without recommended packages. Use software GL on Xvfb with X11 authentication and a private D-Bus session. Keep Cargo and Rustup locations while isolating the temporary home, settings and runtime directory. The graphical processes run as the runner user. No privilege is needed beyond package installation.

Start GNOME Shell directly as the X11 window manager. Require its PID on the session bus, the GNOME Shell window manager name on the root support window and the ShellVersion property. Recheck identity and version after the existing locked WebView runner passes using cached dependencies. Require readiness within 45 seconds with bounded subprocess calls and cap the entire step at four minutes. Terminate the launched process on exit.

A successful hosted run covers GNOME Shell with Mutter on Xvfb. It provides no GDM login, physical display, Wayland, power or lock event evidence. #28 tracks lifecycle coverage. Local unit tests simulate process and readiness outcomes and cannot establish runtime success.
