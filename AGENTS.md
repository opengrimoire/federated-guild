# Federated Guild

Federated Guild lets organizations obtain shared insights and train shared models without giving their raw data to anybody. Each organization calculates on its own device, and one central server combines protected results. It is a free, open-source (Apache 2.0) framework with a desktop app.

The first prototype is in development.

## How to read this file

Every product and architecture statement has one of these labels:

- **Decided:** the maintainer chose it. Do not change it without asking.
- **Proposed:** the current recommendation. The maintainer can still reject it, so confirm it before you build something that is hard to undo.
- **Open:** no choice exists. Ask before you assume one.

Update the label when a decision changes. Keep this file short: it holds durable context, not detailed designs.

## Purpose

Federated learning is useful for organizations and governments, but most do not use it, because they do not know it or find it too technical. The project removes that difficulty. It started in a competition with a tourism cluster in Mexico, and tourism stays a good example, but the product is general.

The typical user is an administrator or analyst with an Excel file, not an engineer or a cryptographer.

## Product

**Decided:**

- Organizations obtain insights and train models without sharing raw data.
- Everything is as frictionless as possible.
- The product is general, not only for tourism.
- It is a desktop app for Linux and Windows, written completely in Rust with GPUI. Mobile and Apple systems are out of scope. Do not prepare code for them.
- The interface is in `apps/desktop`. The app of Scriptorium, another project of the maintainer, is the reference for the look and the controls.
- There is one central server. Do not build device synchronization or a network between equals, as in Ganbaru.
- No real organization uses the project yet. The scenarios are realistic and synthetic, made by the project. It looks for real organizations when it is mature enough.

**Proposed:**

- A study is the central object: a versioned definition of the question, fields, units, periods, bounds, statistics, participants and disclosure rules. Each organization approves its exact content and sees what will leave its device.
- Comparisons with the group come first, then regression from protected sums, and later methods that need many rounds. Neural networks come only for a real need.
- Connecting a messy CSV or Excel file is a central feature, because differences between data stop most real projects.
- The app says when a shared model does not help an organization.
- The interface is in English and Spanish.
- Anybody can host the server. One server holds many separate groups, and servers never talk to each other.

**Open:** who operates the first public server, when real organizations arrive.

## Privacy and trust

These rules are **Proposed**, but treat them as binding until the maintainer changes them. A false claim of privacy is the worst fault that this project can have.

- The server is not trusted with the values of any member. It receives protected numbers and calculates only totals and counts of a group. It also sees who takes part, when, from which network address, and the definition of each study.
- Say exactly who is protected from whom, and what is not protected. Never write "anonymous", "guaranteed" or "audited" without proof.
- Every privacy claim in the documentation or the interface has a test behind it.
- A protected sum does not make its result harmless. Rules for the minimum number of organizations and for repeated or overlapping questions are part of the product.
- Count distinct organizations, never submissions.
- Say "differential privacy" only with declared bounds, sensitivity, a counted budget, and the unit that is protected: a row, a customer or an organization.
- Never invent cryptography. Follow a published protocol, use maintained libraries for primitives, and write down each difference from the paper.
- Members may compete with each other. Information exchange between competitors can break competition law even without raw data, so the defaults avoid future, recent and very detailed commercial values.
- Management of a group moves only by an explicit act of its current administrator, never automatically.

## Architecture

**Proposed:**

- Everything that ships is Rust. Python is only a development tool that checks results against `statsmodels` and `scikit-learn`.
- Domain logic lives in crates that do not depend on the interface library. The app and a program without a screen share the same member runtime.
- The server is one program with one SQLite file. Members make only outgoing HTTPS requests.
- Shared sums use fixed-point integers with declared bounds. Never clip or fill a value silently.

## Engineering rules

- Coding agents write the code, so do not choose a weaker solution only because the better one is more work. The real limits are quality, memory, maintenance and the maintainer's time. The project has no money.
- Own what makes the product different: studies, disclosure rules, data connection and the experience. Reuse mature libraries for the rest.
- Treat files, network messages, the server and other members as hostile. Validate at the boundary, with limits on size and count.
- A process with states has one state type and one owner of its transitions. This matters most for studies and protocol steps.
- There is no telemetry. Logs never contain values, secrets, file names or column names of a member.
- Rust uses edition 2024 and denies unsafe code. `gpui` and `gpui_platform` have one exact version and change together, because GPUI is before 1.0.
- Interface texts live in typed catalogs. Colors come from semantic tokens.
- Tests sit next to the code and describe behavior. A privacy rule has a test with the attack that it stops.
- Do not commit datasets, databases, models or results. Generate synthetic data from a seed.
- Before you add a dependency, check its license, maintenance and advisories. Ask before you add one that ships.
- Comments describe the current code, not its history. There are no compatibility layers until there are users.

## Old system

The old demo is only in the Git history. Commit `e54224c` is the last one that has it. Do not extend, fix or import it. It is not a base for the new product:

- It trains no federated model. The aggregated model is empty, and predictions come from fixed factors.
- Its metrics come from synthetic data on the server.
- Its privacy claims, including an audit, have no support in the code.

## Working rules

- The maintainer's first language is not English. Ask when a request is unclear or has more than one relevant meaning.
- Challenge a technical choice when you see a better option, and explain why. Check current sources, because libraries, protocols and laws change.
- Work in short-lived topic branches from `dev`, with neutral names. Open pull requests into `dev`. Do not push directly to `dev` or `main`, and merge only when the maintainer asks.
- Sign commits. If signing fails, stop and report it.
- Write documentation in simplified technical English: short sentences, active voice and one idea per sentence.
- Use sentence case. Do not hard-wrap paragraphs. Do not use em dashes or double dashes in prose.
- `goal/` holds local planning notes and is ignored by Git. Never commit it or link to it from tracked files.

## Docs

| File | Content |
| --- | --- |
| [docs/architecture.md](docs/architecture.md) | Parts, limits between them, and the flow of a study |
| [docs/privacy.md](docs/privacy.md) | The contract with the users: what each party sees, and what is not protected |
| [docs/secure-sum.md](docs/secure-sum.md) | The protocol that adds values, its limits and its differences from the paper |
| [docs/scenarios.md](docs/scenarios.md) | Synthetic organizations, planted effects, and how the usefulness is measured |
| [docs/try-it.md](docs/try-it.md) | A demonstration for one person, with simulated organizations |
| [docs/install.md](docs/install.md) | The packages, what Windows shows, and what an IT department needs |
| [docs/run-a-server.md](docs/run-a-server.md) | One small server: install, certificate, copy, restore, update and removal |
| [docs/ui.md](docs/ui.md) | The interface: screens, words, states, errors, colors and layout |
| [docs/decisions/dependencies.md](docs/decisions/dependencies.md) | Why each dependency is here |

## Commands

You need Rust, `uv`, `cargo-audit` and the system libraries that [docs/install.md](docs/install.md) names for a build. `rustup` installs the pinned version of Rust. Run `cargo xtask setup` once. It installs the Python packages and a Git hook that checks commit messages.

| Command | What it does |
| --- | --- |
| `cargo xtask validate` | Runs every check, one after the other: format, repository rules, commit messages, lint, build, types, tests, licenses and audits |
| `cargo run -p federated-guild` | Starts the app for development |
| `cargo xtask demo` | Starts the app beside a local server and 19 simulated organizations. [docs/try-it.md](docs/try-it.md) has the steps |
| `cargo xtask shots` | Saves an image of each example state of the app by width, theme and language, in `target/shots`. With a name, it saves one state |
| `cargo xtask package` | Builds the app for release and makes the packages of this system: `.deb` and `.rpm` on Linux, the installer on Windows |
| `cargo fmt --all` | Formats Rust. `uv run --project tools/oracle ruff format tools/oracle` formats Python |
| `cargo test --workspace` | Runs the fast tests. `cargo xtask oracle` compares the statistics with Python. `cargo run -p guild-lab -- federation --members 6` runs studies with real programs |
| `cargo xtask rules` | Finds colors outside the theme and texts outside the catalogs. In a page, it finds a space that is not a name of the scale. In the texts of the app, it finds words that promise too much, words of the makers and dashes. It also finds a crate other than the app that depends on GPUI, and a privacy promise without a test. The length of each text has its own test in `apps/desktop/src/texts/tests.rs`, which `cargo test` runs |

Two groups of tests are slow, so `cargo test` skips them. `cargo test -p federated-guild -- --ignored --test-threads 1 path::` uses the real interface with a real server and 20 organizations, and `validate` runs it. `existing::` opens data folders that an older version of the app made. It needs the folders in `GUILD_OLD_DATA` and `GUILD_USED_DATA`.

Put an exception to an audit in `.cargo/audit.toml` with its date and reason. An advisory with a fix that can be installed is never ignored.
