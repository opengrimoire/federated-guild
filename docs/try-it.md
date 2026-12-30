# Try it alone

A group needs several organizations, so one person cannot see much with an empty app. This command starts the app beside a real server and 19 simulated organizations. Everything stays on your computer, and the command removes the data when you close the app.

```sh
cargo xtask demo
```

The simulated organizations use the same code as a real one. Only their files are synthetic, and they approve each study that fits their file.

## Choose the example

| Command | Group |
| --- | --- |
| `cargo xtask demo shops` | Shops with several branches compare their average ticket. This is the default. |
| `cargo xtask demo region` | Tourism businesses of one region compare the spend of each customer. Each one has one sector. |
| `cargo xtask demo offices` | Municipal offices compare how long each procedure takes. |

`--role administrator` gives you the group, so that you propose the study. `--seed 7` changes the numbers.

## As a member

1. The terminal shows an invitation and the place of your file. Copy the invitation.
2. Paste it in the field "Invitation" and press "Join".
3. Wait in "Studies" until the study arrives. This takes less than a minute.
4. Open the study and press "Connect a file". Choose your file.
5. Go through the steps "File", "Columns" and "Rows". Then press "Check what leaves and decide".
6. Read who sees what. Press "Leaves this computer" to see your numbers. Then press "Approve and take part".
7. Wait for the result. This takes about two minutes.
8. Find a category where your shops are lower than the group. Press its row to see its chart.
9. Press "What left this computer", or open "History", and look at the numbers that left your computer.

## As an administrator

1. The terminal shows the names of the number, the category and its options.
2. Press "Propose a study". Choose a template and go through "Question", "Parts" and "Rules" with these names. The others connect their files with them. Then press "Propose to the group".
3. Open the study, connect your own file and approve.
4. Press "Start now" when enough organizations are ready. The file of an organization can have a number outside the limits of your study. Then this organization does not take part.
5. Read the result.
