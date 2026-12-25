# Install the app

There is no published version yet. The packages come from the workflow `packages` of a pull request on GitHub, or from your own computer with `pnpm --dir apps/client tauri build`. Each run of the workflow also has a file `SHA256SUMS` with the hash of each package.

| System | File | Rights |
| --- | --- | --- |
| Windows 10 and 11, 64 bits | `Federated Guild_…_x64-setup.exe` | Installs for one person, without an administrator |
| Debian, Ubuntu and similar | `Federated Guild_…_amd64.deb` | Needs an administrator |
| Fedora, openSUSE and similar | `Federated Guild-….x86_64.rpm` | Needs an administrator |

There is no AppImage, because the tool that makes it downloads programs without checking their hash.

## Windows

The installer has no digital signature yet. Windows cannot tell who made it, so it can show the message "Windows protected your PC". This message does not say that the file is dangerous, and it does not say that the file is safe.

1. Compare the hash of the file with `SHA256SUMS`. In PowerShell, `Get-FileHash` shows it.
2. If the hash is different, do not open the file.
3. If the computer belongs to an organization, ask its IT department before you continue. A policy can also block the file without an option to continue.
4. Open the installer. "More info" shows the name of the file and the button "Run anyway".

Do not turn off SmartScreen, the antivirus or a policy to install this app. If one of them blocks it, the IT department must decide.

The app needs Microsoft Edge WebView2. Windows 11 has it. If it is missing, the installer downloads it from Microsoft.

## Linux

```sh
sudo apt install "./Federated Guild_0.1.0_amd64.deb"
sudo dnf install "./Federated Guild-0.1.0-1.x86_64.rpm"
```

The app needs a keyring that offers the Secret Service, such as GNOME Keyring or KWallet. Without one, the app says that it cannot open the data.

## For the IT department

| Subject | What the app does |
| --- | --- |
| Program | `federated-guild.exe` in `%LOCALAPPDATA%\Federated Guild`. A rule for one file can use the hash of the installer and of the program. Both change with each version |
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

The Windows uninstaller asks whether it also removes the data of the app. On Linux, the packages keep the data folder. The key stays in the keyring until you delete it there. Without the data, this key opens nothing.
