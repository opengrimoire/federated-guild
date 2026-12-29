# Install the app

There is no published version yet. The packages come from the workflow `packages` of a pull request on GitHub, or from your own computer with `cargo xtask package`. Each run of the workflow also has a file `SHA256SUMS` with the hash of each package.

| System | File | Rights |
| --- | --- | --- |
| Windows 10 and 11, 64 bits | `federated-guild_…_x64-setup.exe` | Installs for one person, without an administrator |
| Debian, Ubuntu and similar | `federated-guild_…_amd64.deb` | Needs an administrator |
| Fedora, openSUSE and similar | `federated-guild-….x86_64.rpm` | Needs an administrator |

There is no AppImage. A package names the libraries that the app needs, so the system installs them with it.

## Windows

The installer has no digital signature yet. Windows cannot tell who made it, so it can show the message "Windows protected your PC". This message does not say that the file is dangerous, and it does not say that the file is safe.

1. Compare the hash of the file with `SHA256SUMS`. In PowerShell, `Get-FileHash` shows it.
2. If the hash is different, do not open the file.
3. If the computer belongs to an organization, ask its IT department before you continue. A policy can also block the file without an option to continue.
4. Open the installer. "More info" shows the name of the file and the button "Run anyway".

Do not turn off SmartScreen, the antivirus or a policy to install this app. If one of them blocks it, the IT department must decide.

The app needs nothing else from Microsoft or from the internet. It draws its window with Direct3D 11, which every supported Windows has. A computer without a graphics card uses the software driver of Windows.

The installer asks only for the folder. Its texts are in English and Spanish, by the language of Windows. `/S` installs without a window.

## Linux

```sh
sudo apt install ./federated-guild_0.1.0_amd64.deb
sudo dnf install ./federated-guild-0.1.0-1.x86_64.rpm
```

The package asks the system for what the app needs:

- Graphics: Vulkan, or OpenGL through EGL when the computer has no driver for Vulkan. Mesa has both, also for a computer without a graphics card.
- A window system: X11 or Wayland.
- The portal of the desktop (`xdg-desktop-portal`), which opens the dialogs that choose and save a file. The package only recommends it, because the usual desktops have it.

The app brings its own font. For letters that this font does not have, it uses the fonts of the system.

The app needs a keyring that offers the Secret Service, such as GNOME Keyring or KWallet. Without one, the app says that it cannot open the data.

## For the IT department

| Subject | What the app does |
| --- | --- |
| Program | `federated-guild.exe` in `%LOCALAPPDATA%\Federated Guild` on Windows and `/usr/bin/federated-guild` on Linux. A rule for one file can use the hash of the installer and of the program. Both change with each version |
| Installer on Windows | It writes the program and `uninstall.exe` in that folder, one shortcut in the Start menu and one on the desktop, and the keys `Software\opengrimoire\Federated Guild` and `Software\Microsoft\Windows\CurrentVersion\Uninstall\Federated Guild` of the person in the registry. It changes nothing for other people of the computer |
| Network | Only outgoing HTTPS requests, to the address in the invitation of a group. The app opens no port and has no telemetry |
| Certificates | The app trusts the authorities of the system. A proxy of the organization that opens HTTPS traffic works if its authority is there. This proxy then sees the same as the server of the group |
| Proxy | The app reads the proxy only from the variables `HTTPS_PROXY` and `NO_PROXY`, not from the settings of Windows |
| Data | `%LOCALAPPDATA%\org.opengrimoire.guild` on Windows and `~/.local/share/org.opengrimoire.guild` on Linux. Private content in the file is encrypted |
| Key of the data | The Credential Manager of Windows, or the keyring on Linux |
| Files of the person | The app reads only the files that the person chooses. It writes a file only where the person saves it |
| Updates | The app does not look for updates and does not install them |

[privacy.md](privacy.md) says which data leaves the computer and who sees it.

## Update and remove

To update, install the new package over the old one. The data stays.

Before you remove the app or change the computer, make a copy in Settings and keep its key in another place. Without the copy, an organization must join its groups again.

The Windows uninstaller asks whether it also deletes the data of the app. The usual answer is no. With yes, it also deletes the key of the data from the Credential Manager. When it cannot delete all the data, it says so and keeps the key. `uninstall.exe /S` removes the app without a window and keeps the data, and `/S /DATA` also deletes the data and the key.

On Linux, the packages keep the data folder. The key stays in the keyring until you delete it there. Without the data, this key opens nothing.

## Build it yourself

You need Rust and a C compiler. `rustup` installs the pinned version of Rust.

| System | What the build needs |
| --- | --- |
| Debian and Ubuntu | `build-essential libfontconfig-dev libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev pkg-config`, and `rpm` for the `.rpm` |
| Windows | The build tools of Visual Studio for C++, and NSIS for the installer |

`cargo run -p federated-guild` starts the app. `cargo xtask package` builds it for release and puts the packages of this system and a file `SHA256SUMS` in the folder `packages` of the build.
