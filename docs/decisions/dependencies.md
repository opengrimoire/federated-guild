# Dependencies

Why each dependency is here. A new package that ships needs the approval of the maintainer. Versions are in the lock files. A new release waits three days before it is installed.

`cargo audit` and `uv audit` find known advisories, and `cargo xtask licenses` finds licenses that do not fit Apache 2.0. `cargo xtask validate` runs them all.

## Part of the app or the server

| Package | Use | Notes |
| --- | --- | --- |
| `serde`, `serde_json`, `thiserror` | Formats and errors | Checked 2026-12-25. Standard choices. The build of the app reads the licenses of its packages with `serde_json` |
| `url` | Reads and checks the address of a server | Checked 2026-12-25. Servo project |
| `jiff` | Calendar dates, and in the app the time zone of the computer | Checked 2026-12-25. Same author as `regex`. The app uses the time zones of the system on Linux, and brings a copy of them on Windows |
| `sha2`, `hkdf` | Hash of a study, keys of the secure sum | Checked 2026-12-25. RustCrypto |
| `nalgebra` | Small matrix of a model | Checked 2026-12-25. Dimforge, used widely |
| `chacha20`, `chacha20poly1305` | Masks and encrypted pieces of the secure sum, and the synthetic data | Checked 2026-12-25. RustCrypto |
| `x25519-dalek`, `ed25519-dalek` | Key agreement and signatures | Checked 2026-12-25. Dalek, used widely |
| `vsss-rs` | Pieces of a secret over GF(256) | Checked 2026-12-25. One author. The author says that it was audited, but no public report was found. Only two functions are used, and the test vectors were compared with an independent implementation |
| `getrandom`, `rand_core` | Random numbers of the operating system | Checked 2026-12-25. RustCrypto and the Rust Random project |
| `zeroize` | Erases secrets from memory | Checked 2026-12-25. RustCrypto |
| `tokio` | Runtime for the network and the timers | Checked 2026-12-25. Standard choice |
| `axum` | HTTP routes of the server | Checked 2026-12-25. Tokio project. Only HTTP/1 |
| `rustls`, with `aws-lc-rs` | TLS of the server, and the reason when a member does not trust a certificate | Checked 2026-12-25. Used widely. The server connects it to `tokio` with its own small wrapper |
| `sqlx` | SQLite files of the server and of a member | Checked 2026-12-25. Only the SQLite driver, with the library included |
| `toml` | Settings of the server | Checked 2026-12-25. Same project as the parser of Cargo |
| `reqwest` | Requests of a member | Checked 2026-12-25. Used widely. Only `rustls`, without cookies, compression or redirects |
| `keyring-core`, `zbus-secret-service-keyring-store`, `windows-native-keyring-store` | Keep the key of the local data in the keyring of the system | Checked 2026-12-27. The parts of `keyring`, used directly, because `keyring` 4.2.0 needs a `zbus` with an advisory (RUSTSEC-2026-0724). Both versions find the same entry. On Linux it asks the desktop through D-Bus, and a computer without a keyring gives an error that the app shows |
| Icons of [Lucide](https://lucide.dev) and Source Sans 3, as files in `apps/desktop/assets` | Icons and font of the app | Checked 2026-12-27. Copied from Scriptorium, another project of the maintainer. ISC and OFL 1.1, each with its text next to the files. The program contains them, so nothing comes from the network |
| `calamine` | Reads Excel files, `.xlsx` and `.xls` | Checked 2026-12-25. Used widely. Older versions had two advisories about memory (RUSTSEC-2026-0436 and RUSTSEC-2026-0628), so 0.39 is the minimum. The program checks the sizes in the file before, and a fault inside the library only refuses the file |

## The interface

The maintainer chose GPUI on 2026-12-27, so that the whole product is Rust. It replaced Tauri, Svelte and the web view, and the repository has none of them any more. Only the app in `apps/desktop` uses these packages.

| Package | Use | Notes |
| --- | --- | --- |
| `gpui`, `gpui_platform` | Window, drawing, keyboard and screen readers | Checked 2026-12-27. Zed Industries, Apache 2.0. Before 1.0, so both have the exact version 0.3.0 and change together. They bring `paste` and `ttf-parser`, which have no maintainer and no known vulnerability. On Linux they need `zbus` 5, which has an advisory without a fix in that version (RUSTSEC-2026-0724). Another program of the same person can use it to stop the dialogs and the screen reader, but not to read data |
| `dirs` | The folder for the data of the app on each system | Checked 2026-12-27. Used widely and very small. GPUI already brings it |
| `unicode-segmentation` | Finds the letters and words of a text, so that the cursor never stops inside one | Checked 2026-12-27. Project of the Unicode crates for Rust, used widely, without dependencies. GPUI already brings it |
| `sys-locale` | The languages that the system prefers, for the first start | Checked 2026-12-27. Made by 1Password, used widely and very small. GPUI already brings it |
| `embed-resource` | Puts the icon and the version into the program for Windows, while the app builds | Checked 2026-12-28. MIT, used widely. GPUI already brings it for its own build, so the lock file has no new package. It starts the resource compiler of the Windows tools. It is not part of the program |

`gpui-component` and `gpui-base` have many finished controls. They are not the first choice, because they are very large, have a new version almost each week, and bring parsers that this app does not need. `gpui-base` is the second choice if an own text field is not good enough.

The lock file names `tauri-winrt-notification`. It is a package of `notify-rust` for Windows, and GPUI uses `notify-rust` only on Linux. So no program contains it, and only its name comes from Tauri.

## Development only

| Package | Use |
| --- | --- |
| `proptest` | Random cases in the Rust tests |
| `rcgen` | Certificates for the test groups of `guild-lab`. Checked 2026-12-25. Part of the rustls project |
| `numpy`, `pandas`, `statsmodels`, `scikit-learn` | Independent results to compare with |
| `mypy`, `ruff` | Check the Python tool |
| `serde_json`, `sha2` in `tools/xtask` | Read the answer of `cargo metadata` for the rules and the licenses, and write the hashes of the packages. Both are already part of the product |

Some tools are programs and not packages of a lock file:

| Tool | Use | How its version is fixed |
| --- | --- | --- |
| `uv`, `cargo-audit` | Python packages, and advisories of the Rust packages | `.github/scripts/install-linux-tools.sh` downloads one exact version and checks its hash |
| `dpkg-deb`, `dpkg-shlibdeps`, `rpmbuild` | Make the packages for Linux. `dpkg-shlibdeps` finds the packages of the linked libraries | The packages of Ubuntu 22.04 on the runner |
| NSIS (`makensis`) | Makes the installer for Windows | The version of the runner image `windows-2022`. Its only plug-in is `System`, which is part of NSIS |
| Images of Ubuntu and Fedora | Clean systems where CI installs each package for Linux and opens the app | The hash of each image, in `.github/workflows/packages.yml` |
| Actions of GitHub | Get the code, keep a build cache, and keep the files of a run | The hash of a commit, with the version in a comment |

## Rejected

| Option | Reason |
| --- | --- |
| Flower, NVIDIA FLARE, DataSHIELD | Good tools for teams with engineers. They need Python, R, containers or certificates in each organization, which is the difficulty that this project removes |
| DAP, Prio, Janus | They need two operators that do not work together |
| Complete libraries for secure sums | No maintained and audited one in Rust fits one server and members that leave |
| `sharks` | It has an advisory without a fix |
| `polars`, `duckdb`, `datafusion` | Too heavy for sums |
| `csv` | It accepts a quote that never closes and joins the rest of the file into one cell. A small own reader refuses it and says the line |
| `rustls-acme` | It obtains certificates alone, but it needs one more package that ships. Certificate files or a proxy are enough for the prototype |
| `cargo-packager` and similar tools | Many packages of their own for three small packages. The tools of each system and one own command, `cargo xtask package`, make them |
| `rfd` | GPUI already opens the dialogs for files through the portal of the desktop, so a second package for dialogs is not needed |
