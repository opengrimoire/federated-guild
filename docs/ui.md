# Interface

Labels such as **Decided** and **Proposed** are explained in [AGENTS.md](../AGENTS.md). Everything here is **Proposed** until the maintainer has judged the first version on a real screen.

The person in front of the app is an administrator or an analyst in a hotel, a chamber of commerce or a public office. This person knows Excel and does not know cryptography. The app never makes them feel that they need it.

## Idea

A study is **an agreement on paper**. It has one page. The page says what is asked, who takes part and what leaves the computer. The same page changes with the state of the study: first it asks for a decision, then it waits, and at the end it has the result.

The app has one signature, and it answers the only question that matters here: which of this is mine?

- **Orange is your organization.** Your numbers in a table, your line in a chart, and your numbers in the history are orange. Nothing else in the app is. That is why there is no orange or yellow for warnings.
- **The line of the computer.** Where data could leave, a strong line separates "Stays on this computer" from "Leaves this computer". Everything under the line is complete: if something leaves, it is there.

## What we do not do

- Locks, shields, green check marks and other pictures that promise security. The app says what happens instead.
- The words "anonymous", "guaranteed", "secure" or "audited". `cargo xtask rules` finds them in the catalogs.
- Cards with one large number, cards inside cards, gradients, glows, colored shadows and large round corners. Space and a thin line are enough.
- An icon beside each heading. The tabs, the parts of the settings and some buttons have one, and a button with only an icon has a tooltip with its name.
- Welcome messages, slogans, and pictures for an empty list.
- Text that repeats what is visible, and a description under a heading.
- Red and green for "worse" and "better". A higher number of days or a lower price is not good or bad by itself.
- A box to confirm that a text was read. The approval of a study is a decision with one button.

## Screens

| Screen          | What it is for                            | What it has                                                                                                                  |
| --------------- | ----------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| Start           | Only while there is no group              | One field for the invitation, and two rows that lead to "Create a group" and "Go on from a copy"                            |
| Studies         | The first screen                          | The studies that need a decision, then those that run, then the results. Each one is a line with its state                   |
| Study           | One page for the whole life of a study    | The question, the step, and at the side the state and what to do now. Then one line for each question of the approval, or the result |
| Connect a file  | A page of the study before the approval   | Three steps: the file, a guess for each column, and the rows. At the side the first lines of the file                        |
| Groups          | Who is in each group                      | The organizations, the server, and for the administrator the invitations and "Propose a study"                               |
| Propose a study | A page for the administrator              | Four steps, and at the side what each organization will send and what it will get                                            |
| History         | A record that a legal department can read | Each study with the numbers that left this computer, and an export                                                           |
| Settings        | A dialog over every page                  | Theme, zoom, text size, motion, language and notifications. Then the copy and the place of the data. Then version and licenses |

The navigation has three tabs in the title bar: Studies, Groups and History. Beside them, one icon changes the theme and another one opens the settings. The number of studies that need a decision stands beside "Studies".

The list of studies has three parts in this order: "Your decision", "In progress" and "Ended". A part without studies is not there. A line has the name of the study, its months and its group on one side, and on the other side a marker of at most four words, with the time to decide or the number of organizations that are ready. A problem with its server stands under the name. The reason of an end is on the page of the study. "Ended" shows 5 studies, and "Show all" brings the others. In a narrow window the marker stands below the name. The whole line opens the study, with the pointer or with Enter. A screen reader says the line as one button with all its texts.

Without studies, the page has one line and at most one button. A member reads that the studies of the administrator appear there. The administrator of a group with enough organizations for a study gets the button "Propose a study", and with fewer the button "Open the group". An organization that no group let in yet reads when it will be in.

Each group is a row that opens, and with one group it is open. "Join a group" and "Create a group" stand in the head of the page.

A new study has four steps: "Template", "Question", "Parts" and "Rules". A template fills the form with a question, a number and a category that a person can change. The form of each template stays as the person left it until the study goes to the group. The core looks at the study after each change, and each problem stands under its field. An empty field is a problem only after the person tried to propose the study, and then the first one gets the focus. The bar says how many problems there are and in which step the first one is. What leaves and what everybody gets stands in the side panel. In a narrow window it comes in the last step, right before the button.

### The frame of a page

One part, `parts/page.rs`, builds every page. It owns the margins, the widths and what stays in place, so a page gives only its content.

| Element | What it has |
| --- | --- |
| Head | The way back on an inner page, the title or the question of a study, a marker of the state and at most two buttons |
| Main column | The content |
| Side panel | The state, what a person can do now, and what helps to decide. It stays in place while the page scrolls |
| Bar | At the bottom, outside the area that scrolls. At the left one line that says what is missing, and at the right the buttons |

- The action of a page is in the side panel or in the bar. The bar is always in sight. The panel is too, except in a window that is lower than the panel: there it scrolls with the page.
- When an action of the panel or of the bar fails, the reason stands there too.
- The page is in the center of the window. From 1000 px of width it has two columns. With less, the state and the buttons of the side panel become the bar, and the rest of the panel goes into the main column.
- The margin at the sides is 32 px with two columns, 24 px with one, and 16 px under 600 px.
- The width is measured at the usual zoom. So a window of 1280 px with a zoom of 200% has the layout of 640 px.
- The keyboard and a screen reader go through the head, the main column, the side panel and the bar, in this order.
- A process with steps shows them in one line, with the current one marked. A step that has its answers has a check, which means only that.

## The approval

This is the most important screen. It answers these questions in this order, on one page without tabs. Each question has its answer in one line, and the detail opens under it with one press.

1. **What is asked?** The question, the periods and the categories, with the words of the study. Each number also says whether the administrator marked it as a price, a sale or a cost, because only these numbers have a delay.
2. **Who asks and who takes part?** The group, its server and the name of each organization. The administrator can be a person without an organization in the group, so there is no name for it.
3. **What do I use?** The file and the column for each field. This stands above the line: it stays on this computer.
4. **What leaves this computer?** The line of the computer, and under it at most how many numbers leave and in how many parts. A press opens the own numbers for each period and category, in orange: a list of the parts, and the table of one of them. They are the numbers before the protection. The protected ones do not exist yet, because each computer makes them when the group is complete. The list has 12 parts at a time, those with own data first. While a part with own data is not in the list yet, a sentence beside the approval says how many are missing. A part without enough data says "Not enough data", because a part with fewer rows than the minimum of the study leaves nothing else.
5. **Who sees what?** The server sees who approves, who takes part and who stops, when and from which network address, the study, and the totals and counts of the group. It does not see the numbers of a member. The members see who takes part, how many approved and the result. The program of each member can also know which ones approved. The administrator sees every study of the group, who approved it and who takes part. It sees the result only when its own organization takes part. Its program signs the list of the ones that approved.
6. **What can others still find out?** The limits that fit this study, in plain sentences. The full list is in [privacy.md](privacy.md).

The answers of questions 5 and 6 are always in sight, one line for each fact that is true for the study. A press opens the whole sentence, and a screen reader gets it without a press. A short line says a part of the truth and never more than the truth:

- It never promises. Only one line says what somebody does not see, and it names its exception in the same sentence.
- It says the consequence for the person, not the mechanism.
- A statement that cannot be shorter without another meaning stays whole in sight.
- These lines come before the button of the approval in the order of the keyboard and of a screen reader.

The side panel has the decision: the time to decide, the file and the buttons. The button says "Approve and take part". The other one says "Do not take part". The first one is there only when the file has no open question, and it works only while the app has the numbers of exactly this file, which are one press away. When the file changed in the meantime, nothing is approved: the page says so and has the new numbers. After "Check what leaves and decide" on the page of the file, this page opens at the line of the computer. A person who said no can decide again until the deadline.

The approval signs the exact definition. The button "The exact text that you approve" opens that definition in a dialog, with its identifier.

After the end of a study, the same questions stay on the page in one closed row, "About this study".

## Connecting a file

The page has three steps, and a person can go to any of them:

1. **File:** the name of the file, "Choose another file" and "How the app reads it".
2. **Columns:** the column for each thing that the study asks.
3. **Rows:** which rows of the file count.

The page opens at the first step with an open question, and at "Rows" when the app has none. The bar says how many answers the app needs and in which step the first one is. A press on that line goes there. The bar also has the way to the step before and to the step after. On "Rows" its main button is "Check what leaves and decide".

- The person chooses the file in the window of the system, or drops it anywhere on the page. More than one dropped file opens nothing, and the page says to drop only one. The page shows the name of the file and never its folder.
- A file that the app cannot read leaves the file before open, with one sentence about the reason.
- "How the app reads it" is a closed row with its answer in a few words. It is open when the app has a question about the reading.
- The first 12 lines of the file stand in a table as they are in the file, with the line of the names in strong letters. With two columns the table is in the side panel at every step, and it marks the columns that the row with the focus uses. With one column it is a closed row. A long text is cut and its tooltip has all of it. The table scrolls in both directions, and it draws only the columns that the window shows, so a file with hundreds of columns stays fast. The arrow keys go from cell to cell.
- The system window for files has no filter by type, because the app explains each file that it cannot read. On Linux without `xdg-desktop-portal`, the page says that this package is missing.
- The app suggests the column of the date, of each field and of each category. The person sees each suggestion with examples from the file, and changes it with a list. The columns that the app suggests come first in the list. A list stays empty when the app has no single suggestion.
- Each thing that the study asks has one row: its name with its unit, the answer beside it, and examples from the file. A question mark has its meaning. In a narrow window the answer stands below the name.
- The date comes from one column, or from a column for each part: the year, the month and, if the file has it, the day. Nothing changes before the year and the month have a column.
- A column of numbers has "Multiply by" for a column in another unit. The number counts when the person presses Enter or leaves the box. A text that is no positive number shows a sentence and changes nothing.
- Only a field that the study adds can count each row as one. A category can also be the same for all rows.
- A column without a name is "Column 3". Two columns with the same name show their number.
- A finding stands beside the thing that it is about, in one sentence with its possible answers as buttons. A finding about the date, a field or a list of categories stands in its row. A finding about the rows stands in the step "Rows", and one about the sheets or the shape of the table stands under "How the app reads it". A finding about something that the study does not ask stands with the rows, so no finding is hidden.
- A finding that waits for the person has a warning sign. One that needs nothing has a quiet sign and quiet letters. One that the person confirmed has a check, and a screen reader says "You said that it is right".
- After an answer, the finding usually disappears with its buttons. The focus then stays in the part of the page of that finding, so the next Tab goes on from there.
- The step "Rows" starts with the count of the rows of the file, each reason to leave rows out, and the rows that the app uses. Then come the findings, and the choices that the person made about totals and equal rows, so each one can be changed. The last part has the columns by which the person leaves out rows, at most 10.
- "Check what leaves and decide" is dim while an answer is missing, and the line of the bar beside it leads to the first open finding. When the file has every answer and the app still sends another one, a press counts when that answer is back.
- The app never leaves out or changes a value without a sentence about it. The page also shows how it reads decimal marks, dashes and dates.
- Each answer counts at once, so there is no "Save".
- A list that joins the texts of the file with the categories of the study shows each text once, with the number of rows only when the app counted them. A column that leaves out rows has the same list, with "Use" and "Leave out".
- A text keeps its line after its answer, so the person can change the answer. A new text goes to the end of the list.
- The list shows 15 texts. "Show more" adds 15, and the focus goes to the first new line.
- The app names at most 50 texts without an answer at a time. The others come when these have their answers.
- "Leave out the ones without an answer" is there while more than one text has no answer. It also leaves out the texts that the app did not name yet.
- In a place that is too narrow for the columns, the choice of a text stands below it.
- The button goes back to the study, at the place with the exact numbers. Only that page has "Approve and take part".

## Words

| Say                                  | Do not say                         |
| ------------------------------------ | ---------------------------------- |
| group, organization, administrator   | federation, node, client, tenant   |
| study                                | job, task, round, session          |
| what will be sent, protected numbers | payload, masked vector, ciphertext |
| too few participants                 | below threshold, k-anonymity       |
| invitation                           | token, credential                  |
| copy of the key                      | key material, seed                 |
| the computers are working on it      | aggregating, round 3 of 5          |

- Sentence case, short verbs, and the same word for the same thing.
- A technical term appears only one step deeper, with its explanation.
- Spanish is written as Spanish for a reader in Mexico: "estudio", "grupo", "organización", "invitación", "quien administra", "lo que se va a enviar". It is not translated word by word.
- A date says the day and the hour of the computer of the person. A deadline also says how much time is left.

## Text

A page shows its answer in one line, and the reason opens with one press. So each text of a catalog has a level, and the level says where it can stand and how long it can be. A test measures every text in both languages, with the longest realistic values.

| Level | Where | Limit |
| --- | --- | --- |
| `label` | The name of a field, a row, a column, a tab or a marker | 40 characters |
| `button` | A button. It starts with a verb | 32 characters |
| `title` | The title of a page, a section or a dialog | 48 characters |
| `line` | A sentence that is in sight | One sentence, 100 characters |
| `help` | The text behind a question mark | Two sentences, 220 characters |
| `detail` | The inside of a row that opens, of a dialog or of a help | Three sentences for each paragraph |
| `given` | A text of a person or of a study, and a sentence that must name things | No limit |

- A `detail` has its own type, so a page cannot show it in sight by accident.
- A heading has no description under it. A row has a label and one line beside it.
- A line says what is true now, with the numbers of now.
- A text that explains a control is a `help`. A text that a person needs to decide is a `line`. A text that only some people read is a `detail`.
- An action that is not possible is dim, and one line beside it says why. It has no line when the reason is in sight already: an empty field beside it, or a part that is still loading.
- A question mark shows its text under the pointer, and also after a press, Enter or Space. A screen reader gets it as the description. A privacy statement is never only there.

## States of a study

The first column is the state in `guild-member`. Each state has one sentence and at most one next action.

| State                    | Sentence                                                                                                                         | Next action                                                |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------- |
| Proposed                 | "Decide by {date} ({time left})"                                                                                                 | Connect a file and approve                                 |
| Proposed, after the date | "The time to decide ended on {date}"                                                                                             | None                                                       |
| Open | "{n} of {invited} organizations are ready". Only for an administrator without an own organization in the group | None. "Start now" when enough are ready, or "Withdraw the study" |
| Declined                 | "You do not take part"                                                                                                           | Decide again, while there is time                          |
| Approved                 | "You approved, and {n} of {invited} organizations are ready"                                                                         | Stop taking part. For the administrator: "Start now" when enough are ready, or "Withdraw the study"|
| Left out                 | "The study started without your organization"                                                                                    | None                                                       |
| Elsewhere                | "Your organization took part, but this computer has no record of it", with the reason of the next table | None                                                       |
| Running                  | "The computers are working on it: keep the app open"                                                                             | Stop taking part                                           |
| Stopped                  | "Your organization stopped", or "The app took your organization out" when the app did it, with the reason of the next table                                                                   | None                                                       |
| Done                     | "Result with {n} organizations"                                                                                                  | Open                                                       |
| Finished | "The organizations have the result". Only for an administrator without an own organization in the group | None |
| Failed                   | "There is no result", with the reason of the next table                                                                          | None             |
| Expired                  | "The result is not available any more", with the reason of the next table                                                       | None                                                       |

While a person can only wait, the page also says what happens next: when the study starts and with how many organizations, what the computers do now, and how long the computers that are off have to come back. A study that every organization approved starts by itself, and the page says so. It says how many organizations are ready and not which ones are missing, so that the page puts no pressure on anybody to take part.

To start a study, to stop taking part in it and to withdraw it are final, so each one asks once more. The question says what happens then, with the numbers of that moment: how many organizations are ready, that the others stay out, and that numbers which already left can still count. A problem stays in the question. The question goes away when the study moves on by itself.

| Reason                      | Sentence                                                                                                                                                              |
| --------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Stopped: person             | "You stopped it."                                                                                                                                                     |
| Stopped: few members differ | "Together, this result and an earlier one could show the numbers of a few organizations." Behind the mark: "The group is almost the same as in an earlier study. The difference between both results could show the numbers of a few organizations."                             |
| Stopped: combination        | "Together with earlier results, this one could show the numbers of a few organizations."                                                                              |
| Stopped: other division     | "Together, this result and an earlier one could show a part that was hidden." Behind the mark: "An earlier study divides the same data in another way, such as other categories, periods or minimums. Both together could show a part that was hidden."                                               |
| Stopped: other numbers      | "An earlier study used another column, another unit or other limits for the same data."                                                                                             |
| Stopped: missing record     | "This computer cannot check if this result and an earlier one together show your numbers." Behind the mark: "Your organization took part in a study about the same months, and this computer has no record of it. So it cannot check if both results together show your numbers." |
| Stopped: contradiction      | "The numbers of the group contradict each other, so your computer did not continue."                                                                                  |
| Elsewhere | "It was from another computer, or before this one came back from a copy." |
| Expired | "Your computer was off for too long." |
| Failed: withdrawn           | "The administrator withdrew it."                                                                                                                                      |
| Failed: not started         | "The administrator did not start it in time."                                                                                                                         |
| Failed: too few approvals   | "Too few organizations approved it."                                                                                                                                  |
| Failed: too few members     | "Too many computers were off."                                                                                                                                        |
| Failed: refused             | "Too many organizations stopped, for example because an earlier study asked for the same data." Then: "Another study can ask for other months or other numbers." |
| Failed: nothing visible     | "No part of the result has enough organizations."                                                                                                                     |
| Failed: damaged             | "An organization sent something that damaged the total."                                                                                                              |

## Errors

The core sends a code with its data, never a sentence. The catalog has the sentence. A test finds a code without a text in one of the languages.

- An error says what happened and what to do, in at most two lines. Its cause is apart, for the people who want to know it.
- An error of a field stands under the field. An error of an action stands beside its button. A problem that continues, such as a server without an answer, stands in one line at the top of the page.
- To be without a connection is normal. The app keeps trying, and says when each server gave its last answer.
- The same problem has two sentences: one for an action of the person, who can try again, and one for the work that the app does alone. A problem that ends without the person has a neutral mark, not a warning.

| Problem                                                              | Sentence                                                                                                                                              |
| -------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| Server without an answer, after an action                            | "The server does not answer. Look at your internet connection and try again."                                                                         |
| Server without an answer, while the app works alone                  | "The server does not answer. The app keeps trying."                                                                                                   |
| Data without its key                                                 | "The key of your data is not in the keyring of the system. If you have a copy, you can go on from it." The cause: "Your data is on this computer. The app changed nothing."|
| Certificate that is not trusted                                      | "The app cannot confirm that this is the right server. Do not continue, and tell the administrator."                                                  |
| Damaged data                                                         | "The data of the app on this computer is damaged. If you have a copy, you can go on from it."                                                         |
| Data of a newer version                                              | "A newer version of the app wrote the data on this computer. Install that version again."                                                            |
| Damaged invitation                                                   | "The invitation is not complete. Copy the whole text again."                                                                                          |
| Used or withdrawn invitation                                         | "The server does not know this invitation. Ask for a new one."                                                                                        |
| File that is not a copy                                              | "This file is not a copy of Federated Guild, or it is damaged."                                                                                       |
| File that cannot be read or written                                  | "The app could not read or write this file. Look if the file is still there, if the disk is full and if another program uses it."                     |
| Wrong key of a copy                                                  | "This key does not open the copy. Look if it is complete and if it belongs to this file."                                                             |
| File that is not a table, or has a format that the app does not read | What the file is, and how to save it so that the app can read it                                                                                      |
| Group with fewer than 20 organizations                               | "With {n} organizations, many parts of the result can stay hidden. A larger group shows more of them." This is a note, and never stops anybody.                                          |
| Commercial numbers that are too recent                               | "Prices, sales and costs need to be at least 3 months old." The cause: "Recent numbers between competitors can break the law."                             |
| Too few organizations to start                                       | "{found} organizations are ready, and the study needs {required}."                                                                                    |

## The history

- The history is one list with each study that got numbers from this computer, from the last one. Each line has the day when the numbers left. The page of a study also leads to its record.
- A record starts with each time that numbers left, with the year and how many they were. The side panel has the approval, the identifier, "Look at the study" and "Save as CSV".
- Below are the numbers before their protection, as on the page of the approval: a list of the parts, and the table of one of them. A period where only the first sum left says "Only that you have enough data", because no number of it left.
- Then it says who took part, who sees what, and what others can still find out, with the same lines as the approval.
- The CSV file has one line for each period of each part. Each line also has the study, the group, the server and the times in universal time, so that nobody needs the app to understand it.

## Results

- The result is one table with a row for each part: its name with the unit, the average of the person, the average of the group, the difference and the number of organizations. In a narrow column the numbers stand below the name.
- The parts with numbers of the person come first. The parts without them come after a heading of their own, and the parts without any visible period are the last rows, with their reason. When more than 4 parts are hidden, one row says how many they are and opens their names.
- The averages of a row are only from the periods where both have a number. The difference comes from the numbers as the page shows them, so a person can check it. A share such as "15% less" does not appear for a percentage or for a number that can be negative.
- A press on a row shows that part below the table, as a chart or as a table with the same numbers. The first part is chosen at the start. A line above it says in how many periods the person is higher or lower.
- One chart is in sight at a time. It has one unit, one axis and at most two series: the group and the person. The parts with numbers of the person share one axis, so a person can compare them when the chart changes. The other parts have their own axis. If not, a large part of others would make the line of the person flat.
- In a chart the own number is orange. The number of organizations is always visible.
- The average of the group is a line or a mark. The spread is a soft band, and its name is "Most organizations". Its help stands in the legend of the chart and says how the band is calculated: one standard deviation below and above the average. The band ends at the bounds of the field.
- The position of the organization is calculated on the device. The app shows the difference with the group, and does not show a rank, because the group does not know one.
- A hidden cell says "Too few participants". It never shows how many there were. The row of a part says when some of its periods are hidden.
- When the average of the person is more than three times the one of the group, or less than a third, the row and the part below ask to check that the column means the same as in the study.
- The pointer and the arrow keys show the numbers of one period.
- Few points stay readable: each point has a mark, and a missing month is a gap. The app never joins its two sides.
- Copied cells work in a spreadsheet. One CSV file has the complete result, and its button is the main one of the side panel.

## Copy

- The app offers a copy at once after the first group, and again when a study ended after the last copy. The offer is at most two sentences and one button, and it never stops the person.
- The key of the copy is shown once. Its window belongs to the app and not to a page, so nothing behind it can close it. Escape does not close it. A person who closes it without a copy of the key gets one warning, and can then close it, because the key can also be on paper. Closing the app is the same act: the app stays open once and shows that warning.
- The app can go on from a copy at the start, and also when its data has no key any more.
- An invitation and the key of a copy stand in a field that nobody can change, with the button "Copy". The button writes the whole text to the clipboard of the system and says "Copied" for 3 seconds. The keyboard copies the selected part of the text.
- The app can go on from a copy only when the data has no key, has another key or is damaged. It never replaces data that a newer version wrote.

## Closing the window

An approved study needs the computer. When the person closes the window during such a study, the app says so and offers two actions: "Keep it open in the background", which makes the window small, and "Close". The key to go back and a press outside take the question away, and the window stays. Without such a study the window closes at once.

## Color

The code of a control uses the names and never a value. The values are in `apps/desktop/src/theme.rs`, one set for the light theme and one for the dark theme.

| Token | Use |
| --- | --- |
| `frame`, `frame_hover` | The title bar, and a control of it under the pointer |
| `surface` | The page, and the tab of the page |
| `raised` | Menus and tooltips |
| `dialog`, `inset` | A dialog, and the area behind the parts of the settings |
| `button`, `key` | A small button beside a control, and a key of a shortcut |
| `hover` | The row or control under the pointer, an open list, and the chosen part of the settings |
| `scrim`, `shadow` | Over the page behind a dialog, and the shadow of the window |
| `rule`, `rule_strong` | Thin lines, and the borders of controls |
| `text`, `text_2`, `text_3` | Main text, labels, and notes and examples |
| `thumb`, `thumb_hover` | The scrollbar, and the same under the pointer |
| `accent`, `on_accent` | The main button, a switch that is on, and the edge of the chosen value |
| `close`, `on_close` | The button that closes the window, under the pointer |
| `select`, `selection` | The focus of the keyboard and the mark of the studies to decide, and the area behind selected text |
| `own` | Only the numbers of this organization |
| `group`, `group_soft` | The group in a chart: average and spread |
| `problem` | The mark of an error, and the sentence of an error under its field. Never a paragraph |

A test checks the contrast in both themes. Text has at least 4.5 with the backgrounds on which it stands. The borders of controls, the focus and the colors of a chart have at least 3. The test does not check thin lines, the scrollbar, disabled controls and the names of the tabs that are not open. A color is never the only difference: the numbers of the person also have the name "You", and their mark in a chart has another shape.

The app follows the light or dark theme of the system until the person chooses one.

## Type and space

One family, Source Sans 3, is part of the app. Weight and space make the hierarchy. All sizes follow the zoom of the app and the text size of the system. The zoom goes from 50% to 200%. The setting "Text size" changes only the text, from 85% to 130%.

| Role                       | Size and line in px | Weight |
| -------------------------- | ------------------- | ------ |
| Question of a study        | 24 / 31             | 600    |
| Title of a page            | 20 / 26             | 600    |
| Section                    | 16 / 22             | 600    |
| Body, table, field, button | 14 / 20             | 400    |
| Note, unit, axis           | 12.5 / 16           | 400    |

The space between two things comes from one scale. A page passes a name of the scale to a part and never writes a number. `cargo xtask rules` finds a padding, a margin or a gap with a number outside the parts.

| Name | px | Use |
| --- | --- | --- |
| `XS` | 4 | Between a label and its note, and between the lines of one thing |
| `S` | 8 | Between an icon and its text, and between two buttons |
| `M` | 12 | Between the rows of a form |
| `L` | 16 | Inside a panel, and between the things of a group |
| `XL` | 24 | Between the groups of a section |
| `XXL` | 32 | Between sections, and between the columns of a page |

- The main column is at most 720 px wide, the side panel is 320 px, prose is at most 480 px and the label of a row is 160 px. These widths have a name in `parts/style.rs`.
- Controls are 32 px high, and 28 px when they are small. The answers to a question are at least 48 px high.
- Corners are 6 px on controls and tooltips, 8 px on menus and at the top of the page, and 12 px on dialogs and the window.
- The window, menus, tooltips and dialogs have a shadow. In the page, only the key of a shortcut has a very small one.
- Digits have equal width in a table and align right. A table says its unit once, above it.
- Only the scrolling moves. A setting turns it off.

## Window and behavior

- The first window is 1280 by 800, and the smallest one is 800 by 560. A smaller screen makes it smaller. The app opens again at its last place.
- The layout works down to 480 px of width and with a zoom of 200%. The title bar has no menu button. Without room for the names, the tabs show only their icons, and a dot takes the place of the number of studies.
- Everything works with the keyboard. A text field has no outline on focus, because the cursor shows it. On everything else, the edge of 1 px takes the color `select`, for the keyboard only.
- Menus and dialogs close with Escape and give the focus back. The key of a copy is the exception.
- Loading shows nothing for 500 ms, and then a short text such as "Loading". Each load ends: with content, with an empty state, or with an error. The error has "Try again" when another try can help.
- A pending button keeps its width. Its label says "Loading".
- An action that cannot be undone asks once, in a dialog of the app that says what will happen. Its button has the verb, never "OK".
- The app tells a person who looks at another program only when that person has something to do: a new study to decide, or a result. The window asks for attention in the list of the system, where the system can do that. The system also shows a notification, which names no study, no group and no organization. A setting turns the notifications off. A press on a notification opens the study, or the list when it is about more than one study. What is in the app at its start is no news.
- A person can copy a field, an invitation, the key of a copy, the exact definition of a study and the cells of a table. Other text of a page cannot be selected, because GPUI 0.3.0 has no selection for text that is not in a field.

## Looking at the result

Nobody can judge a screen from its code. An example state of the app is a scene, and `apps/desktop/src/scenes.rs` has all of them.

- `cargo xtask shots` saves an image of each scene in `target/shots`, by width, theme and language, and with a zoom of 200%. It works only on Linux. `cargo xtask shots NAME` saves the images of one scene.
- `cargo run -p federated-guild` opens the app.
- `cargo run -p federated-guild --features scenes -- --scene controls` opens the scene with all the controls. Another name opens another scene.
- `cargo xtask demo` opens the app beside a local server and 19 simulated organizations.
