# Dependencies

Why each dependency is here. A new package that ships needs the approval of the maintainer. Versions are in the lock files. A new release waits three days before it is installed.

`pnpm run check:audit` finds known advisories, and `pnpm run check:licenses` finds licenses that do not fit Apache 2.0.

## Part of the app or the server

| Package | Use | Notes |
| --- | --- | --- |
| `tauri`, `tauri-build` | Desktop app | Checked 2026-12-25. Maintained by the Tauri program |
| `svelte`, `tailwindcss` | Interface | Checked 2026-12-25 |
| `serde`, `serde_json`, `thiserror` | Formats and errors | Checked 2026-12-25. Standard choices, already part of Tauri |
| `jiff` | Calendar dates without a time zone database | Checked 2026-12-25. Same author as `regex` |
| `sha2` | Hash of a study | Checked 2026-12-25. RustCrypto |
| `nalgebra` | Small matrix of a model | Checked 2026-12-25. Dimforge, used widely |
| `chacha20` | Repeatable random numbers of the synthetic data | Checked 2026-12-25. RustCrypto |

## Development only

| Package | Use |
| --- | --- |
| `vite`, `vitest`, `jsdom`, `playwright`, `svelte-check`, `typescript`, `eslint`, `prettier` | Build and check the interface |
| `proptest` | Random cases in the Rust tests |
| `numpy`, `pandas`, `statsmodels`, `scikit-learn` | Independent results to compare with |
| `mypy`, `ruff` | Check the Python tool |

## Rejected

| Option | Reason |
| --- | --- |
| Flower, NVIDIA FLARE, DataSHIELD | Good tools for teams with engineers. They need Python, R, containers or certificates in each organization, which is the difficulty that this project removes |
| DAP, Prio, Janus | They need two operators that do not work together |
| Complete libraries for secure sums | No maintained and audited one in Rust fits one server and members that leave |
| `sharks` | It has an advisory without a fix |
| `polars`, `duckdb`, `datafusion` | Too heavy for sums |
