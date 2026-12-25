# Privacy

This document is the contract with the people who use Federated Guild. It says what each party sees, what is protected and what is not. Each promise names the test that proves it. A promise without a test is not made.

The [secure sum](secure-sum.md) follows a published protocol, but no external cryptographer has reviewed this code.

## Who sees what

| Party | Sees | Does not see |
| --- | --- | --- |
| Server | Names of members, times, network addresses, study definitions, counts for each cell, totals | Rows, file names, column names, the values of one member |
| Member | The result of the group, who took part, its own data | The values of another member |
| Administrator | The same as a member, and the management of the group | The values of another member |

## What is not protected

- **Totals are visible.** If all members except one join their data, they can calculate the values of the last one. No sum can prevent it.
- **An administrator who invents members** can isolate a real one, together with the server. The defense is the signed list of members, which each person sees before an approval.
- **Members that help the server** lower the protection of the others, because they can subtract their own values from the total. One such member can also send a false count, so that a cell with too few organizations opens. The minimum of organizations for each cell protects against the server alone. The protection of the sum itself needs that fewer than one third of the group help the server.
- **Counts of different groups.** When the group changes between two studies, the counts can show whether one organization has data in a cell.
- **A corrected file.** If one organization changes its data between two equal studies, the difference between both totals shows its change.
- **Several identities of one organization** look like several organizations. The software cannot detect it.
- **False data.** A member can send wrong numbers. The method protects values, not their truth.
- **A very large member** can make almost the whole total, so the total describes that member.
- **A computer with malicious software** protects nothing.
- **A shared model is not anonymous.** Its numbers come from the data of the group.
- **Competition law.** Members that compete with each other can break the law even with totals. Ask a lawyer first.

## Promises

No promise is made yet, because the parts that would prove them do not exist.
