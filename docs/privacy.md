# Privacy

This document is the contract with the people who use Federated Guild. It says what each party sees, what is protected and what is not. Each promise names the test that proves it. A promise without a test is not made.

The [secure sum](secure-sum.md) follows a published protocol, but no external cryptographer has reviewed this code.

## Who sees what

| Party | Sees | Does not see |
| --- | --- | --- |
| Server | Names of groups and members, their public keys, who approves, who takes part and who stops, times, network addresses, study definitions, counts for each cell, totals | Rows, file names, column names, the values of one member |
| Member | Study definitions, who approved, who takes part, the result of the group, its own data. The app shows only how many approved, but the program of each member on the list of a study can get the signed approvals | The values of another member |
| Administrator | Every study of its group, who approved it and who takes part. The result of a study, only when its own organization takes part. Its program signs the list of the members that approved | The values of another member |

## What is not protected

- **Totals are visible.** If all members except one join their data, they can calculate the values of the last one. No sum can prevent it.
- **An administrator who invents members** can isolate a real one, together with the server. The defense is the signed list of members, which each person sees before an approval.
- **A member that lies about where it has data.** The first sum counts the organizations of each cell, and nobody can check the number that one member adds to it. One member can say that it has data in a cell where it has none, or add a larger number. Then a cell with fewer organizations than the minimum opens. If one honest organization is alone in that cell, the result of the cell shows its numbers to the group. The member needs no help from the server. So the minimum of organizations for each cell protects against the server alone and against honest mistakes, and not against a member that lies. The approval page says it.
- **Members that help the server** lower the protection of the others, because they can subtract their own values from the total. The protection of the sum itself needs that fewer than one third of the group help the server. If they are more than two thirds of the group, they can open the numbers of the others, also without the server.
- **Counts of different groups.** When the group changes between two studies, the counts can show whether one organization has data in a cell. Each member stops before its counts leave when the new group is too similar to an earlier one that it knows, so this needs groups that differ by at least the minimum number of organizations. This check also knows the counts of studies that ended early. It compares studies about the same fields and the same months. Two studies about different fields can still show who has data, when their groups differ by one organization. The same happens when a study stops after its counts, and one organization connects its file in another way for the next study.
- **A connection that ends in the middle of a study.** The first sum counts who has data in each cell, and the second one adds the values. If one organization disappears between both, the difference of the counts shows in which visible cells it has data. It does not show its values. The server can cause this, because it can stop a connection. The approval page says it.
- **Averages of a few organizations.** The spread of a cell comes from the sum of the squares of the averages. With five organizations, an average and its spread leave few possible sets of averages. Each average is therefore rounded to one decimal more than its field, so more than one set fits in the cases that the project tried. This makes the search less exact, and it does not prevent it. A person who also knows the average of some organizations, or that the values have few forms, can come close to the others. More organizations for each cell protect better. The approval page says it.
- **A corrected file.** If one organization changes its data between two equal studies, the difference between both totals shows its change. The program refuses the second study when the organization changed a column, a factor, a filter, the categories or an answer about the file, such as what a dash means. It also refuses when the study changed the limits, the decimals or the way to combine the rows of a field, because values between both limits would show themselves. A study with another unit or another meaning for the same field is no exception, because the other organizations can give the same numbers again. It cannot see that the content of the file changed.
- **Combinations of several studies.** Each member refuses a result that would isolate a few organizations together with the earlier results that it knows. It does not know the results of groups that it was not in. The program of the administrator checks the groups that approved each study, because it signs all of them. It does not check who disappeared during a study. So a server that breaks the connection of chosen members in three studies about the same data can get a combination that no program sees. Groups of different administrators have the same limit.
- **Margins.** A study by month and one by month and sector can show a hidden cell through a subtraction. A member refuses the second study when it was in the first one. Otherwise the limit above applies.
- **Future computers.** The key exchange is not safe against a large quantum computer. Somebody who stores the messages today could open them if one exists later.
- **One organization in several groups.** An installation uses the same public key in all its groups. Servers that work together can see that it is the same organization.
- **Several identities of one organization** look like several organizations. The software cannot detect it.
- **False data.** A member can send wrong numbers. The method protects values, not their truth.
- **A very large member** can make almost the whole total, so the total describes that member.
- **A computer with malicious software** protects nothing.
- **A copy of an installation** has the key of the organization and its history. Who has the copy and its key can read both, and can act as this organization. The program encrypts the copy, but it cannot protect a key that is stored next to it.
- **Studies after the last copy.** A restored computer has no record of what the old one sent after the copy. It asks the server for these studies, and refuses every question about their months. A server that hides them can get a second answer about the same months. Make a new copy after each study.
- **A proxy that opens HTTPS traffic.** The app trusts the authorities of the system. Some organizations have a proxy with its own authority there. This proxy sees the same as the server.
- **Competition law.** Members that compete with each other can break the law even with totals. Ask a lawyer first.

## Promises

Each promise has the limits of the section above. `cargo xtask rules` checks that every test in this table exists.

| Promise | Tests |
| --- | --- |
| The server receives, stores and logs no value of one member, no column name and no name of a data file | `leaks`, `finds_each_form_of_a_secret` |
| The server alone cannot open the numbers of one member | `nobody_reveals_both_secrets_of_one_member`, `pieces_under_the_threshold_fit_every_secret` |
| The server cannot shrink a group, add an organization to it or change a key | `the_server_cannot_shrink_the_group`, `the_server_cannot_add_an_organization_that_the_administrator_did_not_sign`, `the_server_cannot_swap_a_public_key`, `attack_a_request_with_the_key_of_the_server` |
| The server cannot say that a cell has more organizations than it has | `the_server_cannot_say_that_a_cell_has_more_organizations` |
| When no member lies about where it has data, a cell with fewer organizations than the minimum is hidden, also when a member leaves between both sums | `attack_a_cell_with_one_organization`, `attack_a_member_that_leaves_between_both_sums`, `small_part` |
| A member refuses counts that isolate a few organizations together with earlier counts about the same fields and months, also when the earlier study ended without a result | `a_second_total_of_counts_cannot_isolate_a_few_members`, `attack_a_member_that_is_missing_only_in_the_second_counts`, `attack_counts_of_a_study_without_a_result` |
| A member refuses the same question with other limits, or with the same rows divided in another way | `attack_other_limits_for_the_same_numbers`, `attack_the_same_rows_divided_by_another_definition` |
| A member refuses a total that isolates a few organizations together with an earlier result that it knows | `attack_two_totals_that_differ_by_one_member`, `attack_a_combination_of_four_totals`, `a_second_study_cannot_isolate_the_member_that_is_missing` |
| When the new group is too similar to the one of an earlier result, a member that knows this result stops before any number leaves | `a_second_study_cannot_isolate_the_member_that_is_missing` |
| A member that connected its file in another way cannot answer the same question again, also when two studies run at the same time | `attack_the_same_question_after_a_member_changed_its_answer`, `attack_the_same_file_with_another_answer`, `two_studies_at_the_same_time_cannot_get_two_answers` |
| The average of one organization leaves with one decimal more than its field, and not with all its decimals | `attack_the_averages_behind_a_published_average_and_spread` |
| A server that lies about a failure cannot get a second total with a few organizations fewer | `false_failure`, `a_second_total_of_counts_cannot_isolate_a_few_members` |
| The server cannot use hidden approvals to get separate groups that isolate a member together | `attack_separate_groups_and_then_all_of_them`, `a_server_that_hides_approvals_cannot_isolate_a_member` |
| The protected numbers leave the server when every member of the study has the result, or when the retention time of the server ends | `a_study_gives_the_totals_and_forgets_the_contributions` |
| The copy of the rows leaves the computer of a member when the study ends, or 60 days after the approval and the exchanges when the server does not answer | `rows_and_secrets_disappear_when_the_server_never_answers_again` |
| The file of a member shows no rows and no keys without the key of the file | `the_file_of_a_member_shows_no_secret` |
| Every number that leaves the computer was in the preview of the approval, and a person can read it later | `a_person_can_read_every_number_that_left_and_saw_it_before`, `nobody_approves_numbers_that_the_program_cannot_show` |
| A copy of an installation shows nothing without its key | `a_copy_shows_nothing_and_opens_only_with_its_key` |
| A restored computer does not answer again about the months of a study without a record, when the server shows that study | `a_restored_computer_does_not_answer_again_about_months_without_a_record`, `a_restored_computer_finds_an_approval_that_it_does_not_know` |
| A restored administrator checks a new group against the groups that it signed before | `a_restored_administrator_knows_its_members_and_studies` |
| An organization of another group on the same server cannot get the signed approvals of a study, and does not learn that the study exists | `the_signed_approvals_go_to_the_group_of_a_study_and_to_nobody_outside` |
| A notification of the system says only that a study needs a decision or has a result. It names no study, no group and no organization | `a_notification_never_names_a_study_a_group_or_an_organization` |

## What the app says before an approval

The approval page has one line in sight for each fact below that is true for the study. The whole sentence of a line opens with one press. The tests show that the fact is real, so nobody reads a warning without a reason or misses one.

| Fact | Name | Tests |
| --- | --- | --- |
| All the other organizations together can calculate the numbers of one | `others_together` | `all_the_others_together_can_calculate_the_numbers_of_one_member` |
| Invented organizations can leave a real one alone in the group | `member_list` | `invented_organizations_can_leave_a_real_one_alone` |
| The group sees how many organizations have data in each visible part, and this can show who has none. The change of the counts shows it for an organization that disappears during the study | `counts` | `the_group_sees_who_takes_part_and_how_much_data_each_cell_has`, `a_member_that_disappears_between_both_sums_shows_where_it_has_data` |
| The group sees the total number of rows of each visible part | `rows` | `the_group_sees_who_takes_part_and_how_much_data_each_cell_has` |
| The average of all rows describes a very large organization. The page says it only when the study has this average | `large_member` | `the_average_of_all_rows_describes_a_very_large_member`, `a_large_member_is_only_exposed_by_an_average_of_all_rows` |
| The averages of a few organizations and their spread leave few possible sets of averages. The page says it only when the study has the average of organizations | `few_averages` | `attack_the_averages_behind_a_published_average_and_spread`, `the_averages_of_a_few_are_only_exposed_by_an_average_of_organizations` |
| One member that lies about where it has data opens a part with one honest organization, and the result shows its numbers | `false_count` | `one_false_count_opens_a_cell_with_one_organization`, `every_study_says_that_one_organization_can_lie_about_its_data` |
| The server and the group know who takes part | `participation` | `the_group_sees_who_takes_part_and_how_much_data_each_cell_has` |
| Organizations that help the server lower the protection when they are one third of the group or more | `helpers` | `helpers_of_one_third_or_more_can_open_two_lists`, `helpers_that_sign_two_lists_open_at_most_one` |
