# Federated Guild

Federated Guild lets a group of organizations compare themselves and train shared models without giving their raw data to anybody. Each organization calculates on its own computer. One server adds protected numbers and learns only totals.

It is for administrators and analysts who have an Excel file, not a team of engineers: hotels of one region, shops with several branches, or public offices that offer the same service.

## How it works

1. An administrator creates a group on a server and invites organizations.
2. Each organization connects the columns of its own Excel or CSV file.
3. The administrator proposes a study: the exact question, fields, periods and statistics.
4. Each organization sees what will leave its computer and approves it.
5. The computers finish the study alone. Each organization sees its position against the group.

## What it does not protect

- The server knows who takes part, when, from which network address, and the definition of each study.
- Everybody in the group sees the totals. If all members except one join their data, they can calculate the values of the last one.
- A member can send false data. The project protects the values, not their truth.
- A computer with malicious software protects nothing.
- Members that compete with each other can break competition law even with totals. Ask a lawyer before you use it between competitors.

[docs/privacy.md](docs/privacy.md) says what each party sees, and names the test behind each claim. The secure sum follows a published protocol, but no external cryptographer has reviewed this code.

## Development

You need Node 24, Rust, `uv`, `cargo-audit` and the [system libraries of Tauri](https://v2.tauri.app/start/prerequisites/). `rustup` installs the pinned version of Rust.

```sh
pnpm install
pnpm run setup
pnpm run validate
```

## License

[Apache 2.0](LICENSE)
