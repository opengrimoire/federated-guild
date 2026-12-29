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
2. Join the group with the invitation.
3. Wait until the study arrives. This takes less than a minute.
4. Open the study and connect your file.
5. Read what leaves your computer. Then approve.
6. Wait for the result. This takes about two minutes.
7. Find a category where your shops are lower than the group.
8. Open the history and look at the numbers that left your computer.

## As an administrator

1. The terminal shows the names of the number, the category and its options.
2. Open the group and propose a study with these names. The others connect their files with them.
3. Connect your own file and approve.
4. Start the study when enough organizations are ready. The file of an organization can have a number outside the limits of your study. Then this organization does not take part.
5. Read the result.
