# Synthetic scenarios

No real organization takes part yet. These scenarios replace them. `guild-lab` generates each one from a seed at run time, and no dataset is stored. They prove that the method works. They do not prove that a real organization needs it.

A range has a public source when one exists. The other ranges are a judgment of the project, and the text says so.

## 1. Hotels, restaurants and tours of one region

- **People:** the analyst of a tourism cluster, and the administrators of small businesses. Each one has a daily report from a point of sale or a hotel system.
- **Question:** how do my income and my average spend for each customer compare with my sector, month by month? What does a holiday, an event or a change of price do to the income of a week?
- **Columns of a file:** date, income, customers, spend for each customer, average price, holiday (yes or no), event (yes or no). Names, order and formats are different in each organization.
- **Categories:** hotel, restaurant and tour. Each organization has one. The chances are 40%, 40% and 20% (judgment).
- **Ranges:** the average occupancy of 70 destinations in Mexico was 55.9% from January to October 2026, with 60.9% on beaches and 51.6% in cities ([DataTur, reported by Vinetur](https://www.vinetur.com/en/20261223113985/hotel-occupancy-fell-to-545-across-70-mexican-destinations-in-october.html)). The scenario uses hotels of 10 to 120 rooms and 35% to 80% of them occupied. The average spend for each customer is 300 to 3,000 MXN (judgment).

## 2. Independent shops with several branches

- **People:** the owners of small chains that buy together. Each one exports tickets or daily sales from its own system.
- **Question:** how do my sales and my average ticket for each product category compare with the group? What does a promotion do to the sales of a week?
- **Columns of a file:** date, branch, category, sales, tickets, average ticket, price index, holiday (yes or no), promotion (yes or no).
- **Categories:** food, clothing, home and personal care. Each organization sells each one with a chance of 80% (judgment).
- **Ranges:** 1 to 6 branches and an average ticket of 80 to 900 MXN (judgment). A review of 81 studies found an average price elasticity of -2.62 ([Bijmolt and others, 2005](https://repository.tilburguniversity.edu/items/813834f9-4626-45f8-ad0a-2920a545e089)). A more recent study of packaged goods in 34 countries found a much smaller average of -0.64 ([record at Tilburg University](https://research.tilburguniversity.edu/en/publications/an-investigation-into-the-evolution-of-marketing-mix-effectivenes/)). The scenario uses -1.5, between both.

## 3. Municipal offices that compare a public service

- **People:** the persons responsible for procedures in several municipalities.
- **Question:** how many days does each type of procedure take here and in the other municipalities, and how are the days distributed?
- **Columns of a file:** folio, date of the request, type of procedure, days until the answer. One row is one request.
- **Categories:** construction license, business permit and property certificate. Each office handles each one with a chance of 95% (judgment).
- **Ranges:** 15 to 200 requests for each type and month, and a median of 3 to 45 days with a long tail of up to 730 days (judgment). The national survey on procedures ([ENCIG 2023](https://www.inegi.org.mx/programas/encig/2023/)) measures experiences with procedures, but the project did not find a public average of days for these types.

## Difficult organizations

Each scenario with 5 or more organizations includes these cases, so that no result depends on clean data:

- One organization is 20 times larger than the others.
- One has only 60% of the weeks, or of the requests in scenario 3.
- One has 10% of its values missing. In scenarios 1 and 2, a value is missing for a complete week.

One more case is only for the tests of import: an organization writes thousands of MXN instead of MXN.

## Planted effects of the model

A file has one line for each day. The days of a week add up to the formula, and a model has one row for each week. The logarithm of the income is

`level + season of the month + price effect × log(price) + holiday effect × holidays + event effect × event days + noise`

| Part | Scenario 1 | Scenario 2 |
| --- | --- | --- |
| Season, typical size | 0.20 | 0.10 |
| Price effect | -0.8 (judgment) | -1.5 |
| Holiday effect for each day | 0.06 | 0.04 |
| Event or promotion effect for each day | 0.10 | 0.05 |
| Noise, standard deviation | 0.15 | 0.12 |

The effect sizes without a source are a judgment. The noise of one week keeps 30% of the noise of the week before. The logarithm of the price moves with a standard deviation of 0.10 and keeps 80% of the week before. Holidays are the public holidays of Mexico and two days of the holy week, the same for all organizations. An event happens in 15% of the weeks and lasts 1 to 4 days.

**Levels of difference.** The effect `k` of organization `i` is `√(1 - t) × common effect + √t × typical size × random normal number`. The number `t` is:

| Level | `t` |
| --- | --- |
| Equal | 0 |
| A little different | 0.1 |
| Very different | 0.5 |
| Nothing in common | 1 |

## How the measurement works

These definitions were written before the first run.

- **Groups:** 3, 5, 10 and 30 organizations. **Histories:** 12 and 36 months of training. **Seeds:** 200 for each combination.
- **Order of time:** the training, then 3 months for the local check, then 6 months that no model and no check has seen. Only these last 6 months count for the errors.
- **Shared model:** ridge regression with organization effects, from fixed-point sums of the training months.
- **Own model:** the same method and the same features, with the rows of one organization only. It is not a weak opponent: both models choose their penalty with the same rule, generalized cross-validation over the same values.
- **Naive forecast:** the average of the same month in the training of the same organization.
- **Error:** the mean absolute error of the logarithm. An error of 0.10 is about 10% of the income.
- **An organization gains** when the shared model has a lower error than its own model. The median error falls by `1 - median error of the shared model / median error of the own model`, over all organizations and seeds.
- **Local check:** each organization compares the weekly errors of both models in its 3 months of check. The app recommends the shared model only if the average improvement is larger than one standard error of that improvement, and if the shared model is not worse than the naive forecast.
- **The check is right** when it advises against a shared model that is worse in the last 6 months. The report also counts how often the check rejects a model that helps.
- **Cells that survive:** the share of all cells of the study, for each category and month of one year, that have at least 5 organizations with at least 3 rows.
- **Noise:** Laplace noise on the sums of a comparison, with a privacy parameter of 0.5, 1, 2 and 5. Half of the parameter protects the sum and half the count. The unit is one row (one request in scenario 3, one day in the others), or one organization with all its months and categories. For one row, the published number is the average of all rows. For one organization, it is the average of the averages of the organizations, which needs less noise. The size of the noise comes from the declared bounds: 0 to 20,000 MXN for the spend, 0 to 5,000 MXN for the ticket and 0 to 730 days. The report gives the median relative error of a published average. The noise does not cover the first sum with the counts, so the real cost is larger.

## Accepted difference with an independent tool

`tools/oracle` calculates the same results from the pooled rows with `statsmodels` and `scikit-learn`. These limits were written before the first run.

| Result | Limit |
| --- | --- |
| Counts of a comparison and of a model | Equal |
| Averages and spreads. The tool rounds the average of each organization in the same way: one decimal more than the field | Relative difference of 1e-9 |
| Coefficients and common level of a model | Absolute difference of 1e-5 |
| Standard errors, penalty and size of the rest | Relative difference of 1e-4 |

## What the measurement decided

The limits existed before the first run: with 10 organizations, a readable comparison shows at least 70% of its cells, and a useful model gives at least 70% of the organizations a lower error and reduces the median error by at least 10%, when the effects differ a little and the history has 12 months. `cargo run --release -p guild-lab -- measure` prints all the numbers.

- **A comparison is useful when enough organizations share each category.** The shops and the offices show almost every cell with 10 organizations. In the region, each organization has only one sector, so 10 organizations show 24% of the cells and 20 show 74%. The supported minimum is 20 organizations. A smaller group works, but it can see few cells.
- **Longer periods do not help.** Quarters show the same share of cells as months, because the limit is the number of organizations and not the number of rows.
- **The shared model did not pass.** With 10 organizations, 66% (region) and 69% (shops) had a lower error, and the median error fell 6% and 9%. More organizations did not change this. The app does not offer models. The sums and the solver stay in `guild-compute`.
- **The shared model helps most with short histories and similar organizations.** With 36 months, the own model is better for most organizations unless the effects are equal.
- **The local check is careful.** With nothing in common, it finds about 95% of the harm. It also rejects more than half of the models that help.
- **Noise is not part of the prototype.** For one row, it costs little. For a complete organization, it makes every average useless in groups of this size.

This evidence comes from synthetic data. It shows that the method works and when it helps. It does not show that a real organization needs it, or how different real organizations are.
