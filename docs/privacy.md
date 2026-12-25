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
- **Members that help the server** lower the protection of the others, because they can subtract their own values from the total. One such member can also send a false count, so that a cell with too few organizations opens. The minimum of organizations for each cell protects against the server alone. The protection of the sum itself needs that fewer than one third of the group help the server. If they are more than two thirds of the group, they can open the numbers of the others, also without the server.
- **Counts of different groups.** When the group changes between two studies, the counts can show whether one organization has data in a cell.
- **A corrected file.** If one organization changes its data between two equal studies, the difference between both totals shows its change.
- **Combinations of several studies.** Each member refuses a result that would isolate a few organizations together with the earlier results that it knows. It does not know the results of groups that it was not in. If the group of the first study and the group of the second one have no common member, nobody sees that a third study with both groups and one more organization isolates that one.
- **Margins.** A study by month and one by month and sector can show a hidden cell through a subtraction. A member refuses the second study when it was in the first one. Otherwise the limit above applies.
- **A fixed set of questions.** After a model, a member refuses another model with other fields about the same data. Choose all the fields at the start.
- **Precision of a model.** The standard errors treat the periods of one organization as independent. Consecutive weeks or months are not, so the real precision is usually lower.
- **Future computers.** The key exchange is not safe against a large quantum computer. Somebody who stores the messages today could open them if one exists later.
- **One organization in several groups.** An installation uses the same public key in all its groups. Servers that work together can see that it is the same organization.
- **Several identities of one organization** look like several organizations. The software cannot detect it.
- **False data.** A member can send wrong numbers. The method protects values, not their truth.
- **A very large member** can make almost the whole total, so the total describes that member.
- **A computer with malicious software** protects nothing.
- **A shared model is not anonymous.** Its numbers come from the data of the group.
- **Competition law.** Members that compete with each other can break the law even with totals. Ask a lawyer first.

## Promises

No promise is made yet, because the parts that would prove them do not exist.
