# Architecture

**Proposed.** The labels have the meaning that `AGENTS.md` gives.

## Situation

A group has few organizations (5 to 30), one server, desktop computers that are often off, and people without technical knowledge. Members may compete with each other. Three choices follow:

- **An exchange is expensive**, because each one waits for computers to be on. The first methods need two or three sums, not hundreds.
- **One operator runs the server.** Methods that need two servers that do not trust each other, such as DAP, do not fit.
- **Members only make outgoing HTTPS requests and ask for news.** Nobody opens a port.

## Parts

| Part | Responsibility | Never does |
| --- | --- | --- |
| `crates/guild-study` | Study format, canonical bytes, hash, validation | Read data |
| `crates/guild-data` | CSV and Excel import, mapping, checks | Send anything |
| `crates/guild-compute` | Local statistics, disclosure rules, model fitting | Network or storage |
| `crates/guild-secagg` | Fixed-point encoding and the secure sum | Network, clock or storage |
| `crates/guild-protocol` | Signed documents of a group and a study, invitations, login, and the group that both sides freeze from the same documents | Storage |
| `crates/guild-member` | Runtime of a member and its program without a screen | Listen on a port |
| `crates/guild-server` | The server program with one SQLite file | Learn the values of one member |
| `crates/guild-lab` | Synthetic data, simulations, many members on one machine | Ship to users |
| `apps/client` | Desktop app with Tauri v2 and Svelte 5, a thin layer over `guild-member` | Hold domain rules |
| `tools/oracle` | Python for development: compares results with `statsmodels` and `scikit-learn` | Ship to users |

No crate under `crates/` depends on Tauri. `pnpm run check:rules` checks it.

## A study

A study is a small, versioned definition: the question, the fields with meaning, unit, period and bounds, the segments, the statistics, the disclosure rules and the participants. The administrator proposes it, and each organization approves its exact hash. Nothing outside the study can be calculated, and there is no way to send code to a member.

## Flow of a study

1. The administrator proposes a study, and the server stores it.
2. Each member checks it against its own rules and history. A person approves it.
3. The approval period ends, and the administrator signs the roster: the members that approved, with the hash of each approval. The app of the administrator does it alone. The group is frozen, and the server cannot change it.
4. The first sum counts organizations for each cell. The disclosure rules hide the cells with too few of them.
5. The second sum adds the values of the cells that are left.
6. Each member calculates the result, and its own position, on its device.

Each sum has the five exchanges of the secure sum. After the approval, the computers do everything alone.

## The server

The server is one program with one SQLite file. It takes one argument, the path of a TOML file with its settings. One server holds many separate groups.

- **Documents.** The server stores the signed documents of a group and checks each signature. It cannot write one, because it has no key of a member or an administrator.
- **States.** One worker owns every change of state. A request only stores a message and wakes the worker. After a restart, the worker continues from the database.
- **Deadlines.** Each exchange has a time limit. A sum has two attempts. When both fail, the study fails with a reason, and nobody has to repair it.
- **Deletion.** Protected messages and totals leave the file when every member of the roster has its result, or when the retention time ends.
- **Limits.** The size of each message, the number of groups, studies and invitations, the rate of requests, and the number of connections have limits.
- **Log.** The log has the start, the end and the kind of an internal error. It has no value, name or secret.

The server uses TLS with certificate files, which it reads again each hour. It can also stay behind a proxy that has the certificate. Without TLS it only listens on the same computer, unless the settings say that a proxy is in front. It does not obtain certificates alone.

A hostile member can use a part of the memory for messages in transit with slow downloads. The limit protects the server, but other members then wait.
