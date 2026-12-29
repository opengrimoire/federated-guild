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
| `crates/guild-app` | What the app does without a window: the key of the data, the look at the servers, groups, proposals, the connection of a file, copies, exports, and the answers for the interface as codes and values | Hold sentences of the interface |
| `apps/desktop` | Desktop app with GPUI: the window, the pages, the controls and the texts. A thin layer over `guild-app` in the same process | Hold domain rules |
| `tools/oracle` | Python for development: compares results with `statsmodels` and `scikit-learn` | Ship to users |
| `tools/xtask` | Rust for development: the checks of the repository, the images of the app, the demonstration and the packages | Ship to users |

No crate under `crates/` depends on GPUI. `cargo xtask rules` checks it. So the program without a screen and the tests use the same core as the app.

The interface opens the dialog of the system that chooses a file, and gives the path to the core. The core reads the file and keeps every choice. A page shows only the name of the file and the values that the core gives. An approval names the revision of the connection that the person saw, so a page that is not current cannot approve something else.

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

## From a file to a study

`guild-data` reads a file and connects its columns with the fields of a study. It never changes the file, and it never decides a doubt alone.

1. **Read.** The program finds the encoding, the delimiter, the sheet and the row with the names. A person sees these guesses and can change them. The size, the columns, the cells and the expanded content have limits. In a workbook with many large sheets, the program stops looking at them after a limit, names the sheets that it does not know, and the person confirms the choice. Web pages, PDF files, `.xlsb`, `.ods` and files with a password get a clear message.
2. **Suggest.** Names, kinds of values and categories give a first connection, in English and Spanish, with a small dictionary on the computer. When two columns are equally good, the choice stays open.
3. **Check.** The program lists every doubt. A doubt that must change stops the connection. A doubt that a person must confirm stays open until the person confirms exactly this text and these numbers. The rest is only information.
4. **Prepare.** Only a connection without open doubts gives rows. The study receives these rows, and nothing else of the file.

These rules prevent a wrong number without a warning:

| In the file | What happens |
| --- | --- |
| `1,234` and no other proof | The person says whether the comma separates decimals |
| `03/04/2025` or `25-01-05`, and no other proof | The person says which number is the day |
| Stored dates next to dates as text | The file stops, because another program probably changed some of them |
| A value outside the limits of the study | It is never clipped. The person confirms that it becomes a missing value |
| A cell with only a dash or `$-` | The person says whether it means zero |
| `####` | It is not a number and not an empty cell. The person must see it |
| Rows with the word total | They are left out, and the person sees them |
| Months between days | They can be subtotals, so the file stops until the person decides |
| Rows with more cells than names | A comma inside a number can move the other cells, so the person confirms them |
| Days without rows, much longer than the usual pause of the file | The person confirms that nothing is missing |
| Equal rows, cancelled rows, new categories, other sheets with the same columns | The person decides |
| The name of the column has another unit or currency than the study | The person decides, also when there is a factor |
| Most values fit only with a factor, or a percentage looks like a part of one | The person decides |

A value keeps nine more decimals than the study until the end of its sum, and it is rounded once.

Some doubts have no sign in the content of the cells, so the program cannot see them:

- The number format of an Excel cell. A cell that shows `$ 5 USD` or `5 thousand` only has the number 5.
- Hidden rows and columns of Excel. The program reads them like the others.
- A column with a correct name and wrong content, or with another meaning than its name says.

The program keeps the connection and not the file. The next file needs answers only for what changed. The saved connection also has the shape of its file: the number of columns, how many columns have each name, the mark of the numbers with two meanings, and the power of ten of the usual value. It has no value. An answer stays only when the next file has the same shape:

- A column stays when the same number of columns has its name.
- The answer for `1,234` does not decide about `1.234`.
- When the power of ten of the usual value changes by two or more, the person confirms it. The program does not see a smaller change of unit.
- Totals and equal rows are asked again for each file.

The names of the columns, the factors, the filters, the categories and the answers also go to the local history. A member that changes them cannot repeat the same question about the same months, because the difference between both totals would show its change. A study with other limits, other decimals or another way to combine the rows of the same field is also a change. Two questions are the same when their fields have the same identifier, the same label or the same column. So a column with a new name cannot answer an old question again. An answer counts only when both files had the same doubt. A new text in a filter or in the categories is not a change. The runtime checks this before the approval, and again in the transaction that writes the protected numbers. A refusal after that is too late, because the others can open the total without the signature of this member.

`cargo run -p guild-lab -- files` reads 57 generated files with these faults. 16 need no help, 3 need one confirmation, 14 need one answer, and 24 get a message that says what is wrong. The last group has files that no program can read without a guess. The generated files are not a sample of real files, so these numbers do not say how often a real file connects.

## The runtime of a member

The app and the program without a screen use the same runtime. It has one SQLite file and makes requests to the server from time to time.

- **Keys.** An installation has one key for its organization, and one more key for each group that it administers.
- **Secrets.** Keys, rows, protocol states and results are encrypted in the file. The key of the file comes from outside: from the keyring of the system in the app, and from a key file in the program without a screen.
- **Rows.** An approval keeps a copy of the rows that the study needs. A later change in the original file does not change them. The copy is deleted when the study ends. If the server never answers again, the study ends alone 60 days after its approval and its exchanges.
- **Servers.** The runtime works with several servers at the same time, so a slow one does not stop the others. A request has a total time limit of 5 minutes.
- **Messages.** The runtime writes each message and the new state together, and sends the message after that. A crash or a lost answer only sends the same bytes again.
- **History.** The runtime checks the group and the question against the earlier results when the study starts, before any number leaves. It checks again before it signs the list of contributors, because some members can disappear in between. A result that would isolate a few organizations stops the study for this member. The counts of the first sum have the same check, and the history has them also when the study ended without a result. So after an organization disappears between both sums, the same group cannot repeat the question about those months. The complete group and the group without this organization differ by one, and a new group must differ from both by at least the minimum of organizations. The history also keeps the numbers that this member sent, encrypted, so a person can check later what left the computer.
- **Copy.** A person can write an encrypted copy of the installation, with its own random key. It has the keys of the organization, the groups, the results, the history and the connections of files. It has no rows and no state of a running sum, because an old state could make a member sign two different things. A study that was open at the copy does not go on after a restore. The restored runtime asks the server for approvals of this organization that it does not know. It refuses every study about the months of these studies. This includes a study that never started, because only the server says so. A restored administrator takes back its newest member list and the groups that it signed. It does not know an invitation that is newer than the copy, so it cannot accept the answer to it. Such an organization needs another invitation.
- **Connections.** The runtime keeps how a person connected a file, encrypted, and offers it for the next study with the same fields.
- **Administrator.** The runtime of the administrator admits organizations that answered an invitation, and starts a study when everybody approved or when the approval ends. It does not start a study when its group and the earlier groups together could isolate a member, or when its own history already says that it would stop.

## The server

The server is one program with one SQLite file. It takes one argument, the path of a TOML file with its settings. One server holds many separate groups.

- **Documents.** The server stores the signed documents of a group and checks each signature. It cannot write one, because it has no key of a member or an administrator.
- **States.** One worker owns every change of state. A request only stores a message and wakes the worker. After a restart, the worker continues from the database.
- **Deadlines.** Each exchange has a time limit. A sum has two attempts. When both fail, the study fails with a reason, and nobody has to repair it.
- **Deletion.** Protected messages and totals leave the file when every member of the roster has its result, or when the retention time ends.
- **Limits.** The size of each message, the number of groups, studies, invitations and member lists, the groups that one address creates in a day, the rate of requests, and the number of connections have limits.
- **Log.** The log has the start, the end and the kind of an internal error. It has no value, name or secret.

The server uses TLS with certificate files, which it reads again each hour. It can also stay behind a proxy that has the certificate. Without TLS it only listens on the same computer, unless the settings say that a proxy is in front. It does not obtain certificates alone.

A hostile member can use a part of the memory for messages in transit with slow downloads. The limit protects the server, but other members then wait. A few addresses can also hold every connection for some time. A public server needs a proxy with its own limits in front. After an operator restores an old copy of the database, the studies that were open must be proposed again.

On Linux only the user of the program can read its files. On Windows the files have the rights of their folder, so keep them inside the profile of the user.

## Complete runs

`cargo run -p guild-lab -- federation --members 6` starts one real server and six real members, each one as its own program. It checks each result against the plain calculation with all rows together. The checks are:

| Check | What happens |
| --- | --- |
| `crashes` | Members are killed again and again, and the server is killed when a new step starts  |
| `absences` | Members disappear at different steps and come back after the end |
| `late-signature` | One signer disappears, and a late member finishes the sum |
| `rollback` | The server goes back to an old copy and tries again with the same members |
| `false-failure` | The same, but without one member, which would show its values. The members refuse |
| `small-part` | One part of the result falls below the minimum between both sums |
| `leaks` | A search for private values in the traffic, the databases and the logs |

`cargo run --release -p guild-lab -- federation --members 30` runs a larger group, after a release build of `guild-server` and `guild-member`. `--only` runs one check, and `GUILD_LAB_KEEP=1` keeps the files.

A test of `guild-lab` also follows the complete path through `guild-app`, with one real server and several installations: create a group, join, propose, connect a file, approve, and read the result and the numbers that left.

Two tests of the app follow the same path from the real interface, as an administrator and as a member, with one real server and 20 organizations. `cargo test -p federated-guild -- --ignored --test-threads 1 path::` runs them, and so does `cargo xtask validate`.
