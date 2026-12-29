# Federated Guild

Federated Guild lets a group of organizations compare themselves without giving their raw data to anybody. Each organization calculates on its own computer. One server adds protected numbers and learns only totals.

It is for administrators and analysts who have an Excel file, not a team of engineers: hotels of one region, shops with several branches, or public offices that offer the same service.

## How it works

1. An administrator creates a group on a server and invites organizations.
2. The administrator proposes a study: the exact question, fields, periods and categories.
3. Each organization connects the columns of its own Excel or CSV file.
4. Each organization sees what will leave its computer and approves it.
5. The computers finish the study alone. Each organization sees its position against the group.

## Try it

`cargo xtask demo` starts the app beside a local server and 19 simulated organizations, so that one person can see the complete path. [docs/try-it.md](docs/try-it.md) has the steps. Install the tools of [Development](#development) first.

[docs/install.md](docs/install.md) explains the packages for Windows and Linux. [docs/run-a-server.md](docs/run-a-server.md) explains how to run a server.

## What it does not protect

- The server knows who takes part, when, from which network address, and the definition of each study.
- Everybody in the group sees the totals. If all members except one join their data, they can calculate the values of the last one.
- A member can send false data. The project protects the values, not their truth.
- A computer with malicious software protects nothing.
- Members that compete with each other can break competition law even with totals. Ask a lawyer before you use it between competitors.

[docs/privacy.md](docs/privacy.md) says what each party sees, and names the test behind each claim. The secure sum follows a published protocol, but no external cryptographer has reviewed this code.

## Development

Everything is Rust. You need Rust, `uv`, `cargo-audit` and the system libraries that [docs/install.md](docs/install.md) names for a build. `rustup` installs the pinned version of Rust.

```sh
cargo xtask setup
cargo xtask validate
cargo run -p federated-guild
```

## License

[Apache 2.0](LICENSE)
