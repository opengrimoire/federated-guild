# Secure sum

**Proposed.** This document specifies `crates/guild-secagg`. It comes before the code, and the code follows it.

The server adds the numbers of the members and learns only the total. This stays true when some members disappear, and when the server lies about who disappeared. Each member then checks the total itself.

The project did not invent this protocol. It is the protocol of [Bonawitz and others, 2017](https://eprint.iacr.org/2017/281), figure 4, with every part that the paper marks as necessary against an active server. No external cryptographer has reviewed this specification or its code.

## Parties and trust

| Party | What it does | What the protocol assumes |
| --- | --- | --- |
| Member | Holds one identity key and a vector of whole numbers | Follows the protocol. Some members can help the server |
| Server | Carries every message and calculates the total | Nothing. It can lie, drop, delay, repeat and change messages |
| Administrator | Signs the list of identities of the group | The list contains real organizations |

Each member gets the identities of the others from the list that the administrator signs, never from the server alone. The paper calls this a public key infrastructure. Without it, the server could invent every other member.

**What is protected.** Suppose that fewer than one third of the frozen group help the server. Then the server and its helpers learn the total of the contributors and nothing more about the numbers of one honest member. They can subtract the numbers of the helpers from the total. So the total hides an honest member only among the other honest contributors.

**What is not protected:**

- **A member can send wrong numbers.** The protocol protects values, not their truth. This also applies to the first sum of a study, which counts the organizations of each cell. One member can say that it has data in a cell where it has none, or send a count of 5. It needs no help from the server. Then a cell with too few organizations can open, and the result of a cell with one honest organization shows the numbers of this one. So the minimum of organizations for each cell holds against a server alone, and not against a member that lies.
- **Many members together.** The members see the data that proves the total. A coalition of `t` or more members can therefore open the others also without the server.
- **Anybody can stop a sum.** A member that sends bad messages, or a server that sends none, makes it fail. A failure reveals no values.
- **What the total says.** A correct total can still describe somebody. The disclosure rules in `guild-compute` decide which totals are allowed.
- **A future quantum computer.** The key agreement uses X25519. Somebody who records the traffic today and has such a computer later could open it.

## Primitives

The project writes no primitive. Each one comes from a maintained library.

| Use in the paper | Choice | Library |
| --- | --- | --- |
| Signature `SIG` | Ed25519, with strict verification | `ed25519-dalek` |
| Key agreement `KA` | X25519, then HKDF with SHA-256 | `x25519-dalek`, `hkdf`, `sha2` |
| Encryption `AE` | ChaCha20-Poly1305 | `chacha20poly1305` |
| Secret sharing `SS` | Shamir over GF(256) with the field polynomial of AES (`0x11b`), one polynomial for each byte | `vsss-rs` |
| Generator `PRG` | HKDF with SHA-256, then ChaCha20 | `hkdf`, `chacha20` |
| Random numbers | The operating system | `getrandom` |

The authors of `vsss-rs` say that it had security audits. No public report was found on 2026-12-25, so this project does not repeat that claim. It uses only two functions: split and combine for bytes.

## Terms of a sum

All members must agree on these terms before the first message:

- **Context:** 32 bytes. It is a hash of the id of the proposal, which sum of the study it is, and the number of the attempt. The proposal is a document that the administrator signed, and its id covers the group, the member list and the study. `guild-protocol` calculates it.
- **Length** of the vector, up to 200,000 numbers.
- **Bounds:** the smallest and the largest value of each number of one member. A count goes from 0 to 1. A value goes from `-bound` to `bound`, and `guild-compute` calculates each bound from the study.
- **Minimum group:** the smallest frozen group that the study accepts.
- **Minimum of contributors:** the smallest number of organizations in a total. It is never under 3.

The second sum of a study also has a **basis**: the checked total of the first one. The basis fixes who can take part.

`n` is the size of the frozen group, from 3 to 100. The threshold is `t = floor(2n / 3) + 1`, from figure 5 of the paper, for a server with helpers. The smallest accepted number of contributors is `q`, the larger of `t` and the minimum of contributors.

| Frozen group | Threshold | Members that can disappear | Helpers that the claim allows |
| --- | --- | --- | --- |
| 5 | 4 | 1 | 1 |
| 10 | 7 | 3 | 3 |
| 20 | 14 | 6 | 6 |
| 30 | 21 | 9 | 9 |

With a minimum of 5 contributors, nobody can disappear from a group of 5.

The server must not choose who is in the frozen group. If it could, it would freeze two halves of the members and then all of them, and no single member would see all three totals. So the program around this protocol follows three rules:

- **The administrator signs the roster.** It lists the members that approved the study, with the hash of each approval. The frozen group is exactly this roster in every attempt and in both sums. A member refuses any other group.
- **One approval carries the keys of every attempt.** So a new attempt needs no new approval, and the server has no reason to change the group.
- **Each sum has at most two attempts.** Then the study fails, and a new one is an act of the administrator. A total opens only with the signatures of more than two thirds of the roster. So more than one third of the roster signed the lists of both attempts, and this is more than the helpers that the claim allows. At least one honest member signed both. It wrote the first list into its history before it signed, so it signs the second list only when it has the same contributors, or when the two lists differ by at least the minimum of contributors.

The server also says who approved, so it can hide approvals. It could get a first study with one half of the members, a second one with the other half, and a third one with both halves and one more member. No member is in all three groups. But the administrator signs every roster, so its program knows all of them. Before it signs a new one, it looks at its earlier rosters for overlapping months with a field of the same name or label. When there are three or more different groups, each one must contain the smaller ones. If not, the program does not sign, and the study does not start. It counts every roster that it signed, also when the study failed later, because only the server says that a study failed.

Inside a roster, the members that disappear can be different in each study. Three such lists of contributors can still form a combination that no single member sees. [Privacy](privacy.md) lists it as a limit.

## Encoding

- Numbers are signed 128-bit integers. `guild-compute` turns values into integers with declared bounds.
- Before the start, each party checks that `n` times each bound fits in a signed 128-bit integer. A total can then never wrap.
- A number outside its bounds stops the local step with an error. Nothing is cut or replaced.
- The sum works modulo `2^128`. A number is written as 16 bytes, with the lowest byte first. Integers in hashes are written with the highest byte first: counts with 4 bytes, and bounds and totals with 16.
- A set of members is a number of 16 bytes, with the highest byte first. The lowest bit is the first member of the group.
- Each message has one possible form, and its length follows from the group and the terms. `crates/guild-secagg/vectors` has a complete example with fixed secrets. Another implementation can use it to check the keys, the session, the decryption of the pieces, the masks, the signatures and the total. It cannot repeat the random choices of the example, such as the pieces and the nonces.
- After the sum, each party refuses a total with a number outside `contributors × bounds`. A wrong mask changes every number to a random one. Each random number passes with a chance of about `contributors × (largest - smallest) / 2^128`, with the bounds of that number. For a count in a group of 30, this is less than `2^-122`. For the largest numbers of a model this check is weak, so it is not the only one: the check of the total also compares each secret with a public key or a commitment.

## Session

The session is a hash that names one attempt with one frozen group:

`SHA-256("federated-guild secure-sum 1 session" | context | basis | length | bounds of each number | minimum group | minimum of contributors | n | t | for each member: identity, mask key, share key)`

Members are in the order of their identity bytes. The position of a member in this order, plus one, is its coordinate in the secret sharing. Each text label has its length in front, as one byte.

The basis is 32 zero bytes for the first sum. For the second one it is a hash of the session, the contributors and the checked total of the first one. Two members that see different counts then have different sessions, and no sum can mix them.

The session goes into every derived key, every encryption and every later signature. If the server shows different groups to two members, they get different sessions and cannot read each other's pieces.

Derived keys are `HKDF(salt = session, secret, label | first identity | second identity)` with 32 bytes. The label is `"federated-guild secure-sum 1 "` and the purpose. ChaCha20 uses each mask key with a nonce of zeros, because each key makes only one mask. There are three purposes: `share` (sender, then receiver), `pair mask` (lower identity, then higher) and `own mask` (the member twice).

## The five exchanges

`U1` to `U5` are the sets of the paper.

### 1. Keys

Each member makes two new X25519 key pairs from 32 random bytes each: the share key `c` and the mask key `s`. It signs `"federated-guild secure-sum 1 keys" | context | c | s` with its identity key and sends all of it with its approval.

The server freezes the group `U1` and sends the signed keys of everybody in it.

### 2. Shares

The member checks all of this, and stops if something fails:

- The group has `n` members, with `n` at least the minimum group and at least `q`.
- The identities are exactly the ones of the signed roster, and each one appears once.
- Each signature is correct for this context.
- All `2n` public keys are different, none of them has a low order, and each one is a number under `2^255 - 19`. X25519 also accepts larger numbers as other names of the same points.
- The member itself is in the group with its own two keys.
- If the sum has a basis, the group has the same identities as before, and the member itself contributed to the first sum. The size `n` and the threshold stay the same, also when somebody left between both sums.

Then it takes 32 random bytes as the seed `b` of its own mask. It splits `b` and the secret of its mask key `s` in `n` pieces each, so that `t` pieces are necessary. A piece travels without its coordinate, because the position of the receiver is the coordinate. For each other member, it encrypts both pieces with the derived `share` key and a random nonce. The session and both identities are authenticated with it.

The server waits for at least `q` members (`U2`) and gives each one the pieces that are addressed to it.

### 3. Contribution

The member needs pieces from at least `q - 1` other members, each one in the group and not repeated. If the sum has a basis, each one must be a contributor of the first sum. The member opens all of them now. If one does not open, it stops, and it has sent no numbers.

It sends `y = x + PRG(own mask) + sum of the pair masks (mod 2^128)`. For each other member in `U2`, the pair mask is added if the own identity is higher and subtracted if it is lower. So the pair masks cancel in the total.

It also commits to the seed of its own mask: `SHA-256("federated-guild secure-sum 1 own mask commitment" | session | own identity | b)`. The seed has 256 random bits, so the commitment does not help to find it.

Then it signs `"federated-guild secure-sum 1 contribution" | session | commitment | SHA-256(y)`. The paper has no commitment and no such signature. The check of the total needs both.

The server waits for at least `q` members (`U3`) and sends the list of contributors to them.

### 4. Confirmation

The member checks that the list has at least `q` members, that it contains itself, and that everybody in it is in the `U2` that this member saw. The runtime also applies the disclosure rules to the list. Then the member signs `"federated-guild secure-sum 1 contributors" | session | U2 | list`. The paper signs only the list. With `U2` in the signature, the server cannot say later that somebody else sent pieces and left.

**A member signs one list for each session.** The state after the signature remembers the list and cannot sign again. So two lists of one session cannot both open. Each one needs `t` signatures. The `f` helpers can sign both, but each honest member signs one, so both lists together need `2(t - f)` honest members. This is more than the `n - f` that exist, for every group from 3 to 100 with `f` under one third.

The server waits for at least `t` signatures (`U4`) and sends them to the members that signed. A contributor that comes later can still sign and reveal until the sum ends.

### 5. Reveal

The member checks that there are signatures of at least `t` different members of the list, and that all of them are correct for its own `U2` and for the list that it signed itself. Then it sends one piece for each member of its `U2`:

- for a contributor, the piece of `b`
- for a member that left before its contribution, the piece of the secret of `s`

It never sends both, and it never sends a piece of a share key. After this message, the member erases every secret of the session.

With the messages of at least `t` members (`U5`), the server recovers `b` of each contributor and the mask secret of each member that left. It uses exactly `t` pieces, and it takes each coordinate from the identity of the sender.

## Check of the total

The disclosure rules use the first total, which counts the organizations of each cell. If only the server calculated it, the server could say that 5 organizations have data where only one has. Members would then send their values for that cell. So nobody believes a total that comes from the server.

The server publishes an **opening** to the group: the list of contributors, at least `t` signatures of exchange 4, `b` of each contributor, the mask secret of each member that left, and each `y` with its signature. Everybody, also the server, calculates the total from it with the same code:

1. The list has at least `q` members of the group. If the sum has a basis, they all contributed to the first sum.
2. At least `t` different members of the list signed it together with `U2`. If this member signed a list, it is the same one.
3. Each `y` has the correct length and the signature of its member for this session.
4. Each recovered mask secret belongs to the public key of its member, and each recovered `b` belongs to the commitment that came with `y`.
5. The total is the sum of all `y`, without the own masks and without the pair masks of the members that left. Each number is inside `contributors × bounds`.

So the server cannot change any part of the total. The members signed `y`, the commitment to `b`, `U2` and the list, and the public keys are in the session. Step 5 finds a damaged total that comes from a member that did not follow the protocol, except when the bounds are very wide.

A member that was absent in the last exchanges can do the same check later. It needs no secret. Only a checked total can be the basis of the second sum or reach the disclosure rules.

The opening has `contributors × length × 16` bytes. The numbers of each contributor are a separate download, so a computer never holds all of them in memory.

## States

Each step takes the state and returns the next one, so a program cannot repeat a step by accident.

| State | Secrets in it | Next |
| --- | --- | --- |
| Prepared | Secrets of `c` and `s` | Shared |
| Shared | Secrets of `c` and `s`, seed `b`, own pieces | Contributed |
| Contributed | Pieces of others and its own | Confirmed |
| Confirmed | The same, and the signed list | Waiting |
| Waiting | None. The public session and the signed list | Checked total |

A state can be written to bytes, because a computer can turn off between two exchanges. The runtime has four duties that this crate cannot check:

1. It stores the new state and the message together before it sends the message. After a crash it sends the same bytes again.
2. It encrypts stored states, and deletes them when the sum ends or its time is over.
3. It uses the keys of an approval in one session only. If the server shows two groups or two sets of terms for the same context, it accepts the first one and refuses the other. It never makes two contributions with different numbers in one session, so it freezes the table of the member at the approval.
4. It writes the list of contributors into the disclosure history before the member signs in exchange 4, together with the counts and the selection that the sum uses. From that signature on, `t` other members can finish the sum without this one. So the member treats the total as published, also when it never sees it. Before the signature, it compares the list with every list in the history about the same fields and months, of counts and of values, also from studies that ended early.

An old backup of a state could make a member sign two lists. The runtime therefore leaves these states out of every backup.

## Failure cases

| Case | What happens |
| --- | --- |
| Fewer than `q` members in exchanges 1 to 3 | The attempt fails. No masks were revealed |
| Fewer than `t` members in exchange 4 or 5 | The attempt fails. The server cannot open the masks |
| A member disappears after its pieces and before its numbers | The sum continues without it |
| A member disappears after its numbers | The sum contains its numbers |
| The server changes a key, a piece or a list | A signature or a decryption fails, and the member stops |
| The server repeats an old message | The context or the session is different, and the member stops |
| The server says that a finished sum failed | The new attempt has new keys. The disclosure history treats the first total as published, and refuses a second list of contributors that differs by fewer members than the minimum |
| The server publishes a wrong total or a wrong count | The check of the total fails, and the member sends no values |
| The server gives different counts to two members | At most one of them passes the check. The basis also separates their sessions |
| A member sends a wrong piece | The recovered secret does not fit its public key or its commitment. The attempt fails and reveals no values. The server does not search for a set of correct pieces |

## Differences from the paper

| Difference | Why it is safe |
| --- | --- |
| The signature of exchange 1 also covers the context | It only refuses more. The paper runs the protocol once, and here there are many sums |
| The session is part of every derived key, encryption and signature | It adds public data to the input of a hash that the proof treats as random. Honest members with the same view get the same keys, and others fail |
| The group size is not known before exchange 1, so `t` comes from `n` | Each member calculates `t` from the roster that the administrator signed. The group must be exactly this roster, so the server cannot make it smaller |
| Pieces are opened in exchange 3, not in 5 | The same check happens earlier, before the member sends its numbers |
| The secrets are byte strings, and each byte has its own polynomial over GF(256) | Fewer than `t` pieces say nothing about each byte, and the polynomials are independent. The paper allows any field that is larger than the group |
| Both sets `U2` and `U3` need `q` members instead of `t` | It only refuses more |
| The disclosure rules can refuse a list of contributors | A refusal is the same as a member that disappears |
| Exchange 3 also has a commitment to `b`, and a signature of the commitment and the masked numbers | The signature covers data that the server already has. The commitment is a hash of a random secret with its own label. The proof treats the hash as random, so the commitment says nothing before `b` is public |
| The signature of exchange 4 also covers `U2` | It only refuses more. Honest members with the same list and another `U2` do not finish together |
| The server publishes the opening to the members, and each one checks the total | The members now see what the server sees. The proof for a server with helpers covers this joint view, with fewer than one third of helpers. The paper also protects against any number of members without the server, and this property is lost for `t` or more members |
| The second sum depends on the checked result of the first one | The basis is one more public value in the session. Each sum has its own new keys |
| The private channel with the server is TLS. Each member logs in with a signature, and the pieces of exchanges 2 and 5 have no signature of their own | The proof against an active server does not need a secret channel, because the server is the adversary. The channel protects against others on the network |

Two properties of the paper stay as conditions here. The hash behind the masks is treated as a random oracle. The proof is for one run with a fixed set of helpers, and new keys keep the runs separate.

## What each party learns

| Party | Learns |
| --- | --- |
| Server | Who takes part in each exchange and when, the public terms, and the total. It also learns `b` of each contributor and the mask secret of each member that left before its contribution. They open nothing else |
| Member | Who is in the group, who contributed, the opening and the total |
| Helper of the server | The same as both, and its own numbers |

## Limits of the implementation

- Secrets are erased from memory after use, as far as Rust allows it. The compiler can leave copies, and `vsss-rs` does not erase its internal polynomials.
- The tests cover the attacks in this document. They do not replace a proof or an external review.
