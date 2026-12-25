"""Compares results of Federated Guild with independent tools.

The program reads the cases of `guild-lab oracle` from the standard input. It calculates each result again
from the pooled rows, with pandas, statsmodels and scikit-learn. `docs/scenarios.md` defines the accepted
differences.
"""

import json
import sys
from dataclasses import dataclass, field
from typing import Any

import numpy as np
import numpy.typing as npt
import pandas as pd
import statsmodels.api as sm
from sklearn.linear_model import Ridge

AVERAGE_LIMIT = 1e-9
COEFFICIENT_LIMIT = 1e-5
ERROR_LIMIT = 1e-4
PENALTIES = [10 ** (step / 4) for step in range(-16, 9)]

Json = dict[str, Any]
Matrix = npt.NDArray[np.float64]


@dataclass
class Report:
    """The largest difference of each kind in one case.

    Attributes
    ----------
    differences
        The largest difference for each kind of number.
    problems
        A text for each difference over its limit.
    """

    differences: dict[str, float] = field(default_factory=dict)
    problems: list[str] = field(default_factory=list)

    def equal(self, name: str, found: object, expected: object) -> None:
        """Check two values that must be the same.

        Parameters
        ----------
        name
            What the values are.
        found, expected
            The values of Federated Guild and of the independent tool.
        """
        if found != expected:
            self.problems.append(f"{name}: {found} is not {expected}")

    def close(self, name: str, found: float, expected: float, limit: float, *, relative: bool) -> None:
        """Check two numbers that can differ by a limit.

        Parameters
        ----------
        name
            What the numbers are.
        found, expected
            The numbers of Federated Guild and of the independent tool.
        limit
            The largest accepted difference.
        relative
            Whether the limit is a part of the expected number.
        """
        difference = abs(found - expected) / (abs(expected) if relative else 1.0)
        self.differences[name] = max(difference, self.differences.get(name, 0.0))
        # A number that is not finite is also a problem.
        if not difference <= limit:
            self.problems.append(f"{name}: {found} is not {expected}")


def check_comparison(study: Json, rows: pd.DataFrame, cells: list[Json], report: Report) -> None:
    """Compare the cells of a study with one measure and one segment.

    Parameters
    ----------
    study
        The definition.
    rows
        The pooled rows.
    cells
        The result of Federated Guild.
    report
        Where the differences go.
    """
    definition = study["fields"][0]
    unit = 10 ** definition["decimals"]
    known = rows.assign(
        level=[levels[0] for levels in rows["levels"]], value=[row[0] for row in rows["values"]]
    )
    known = known.dropna(subset="value")
    size = known.groupby(["season", "level", "organization"])["value"].transform("size")
    known = known[size >= study["rules"]["min_rows"]]
    expected = {
        key: cell
        for key, cell in known.groupby(["season", "level"])
        if cell["organization"].nunique() >= study["rules"]["min_organizations"]
    }
    report.equal("visible cells", len(cells), len(expected))
    for cell in cells:
        group = expected[(int(cell["period"][-2:]) - 1, cell["levels"][0])]
        averages = group.groupby("organization")["value"].mean()
        report.equal("organizations", cell["organizations"], len(averages))
        report.equal("rows", cell["rows"], len(group))
        for name, values in (("all_rows", group["value"]), ("by_organization", averages)):
            mean, deviation = values.mean() / unit, values.std(ddof=1) / unit
            report.close("average", cell[name]["mean"], mean, AVERAGE_LIMIT, relative=True)
            report.close("spread", cell[name]["deviation"], deviation, AVERAGE_LIMIT, relative=True)
        top = definition["max"] / unit
        for bar in cell["histogram"]:
            value = group["value"] / unit
            below = value <= top if bar["to"] == top else value < bar["to"]
            report.equal("bar", bar["rows"], int(((value >= bar["from"]) & below).sum()))


def transformed(study: Json, rows: pd.DataFrame, term: Json) -> tuple[Matrix, float]:
    """Read a number of the model.

    Parameters
    ----------
    study
        The definition.
    rows
        The pooled rows.
    term
        The field and its transformation.

    Returns
    -------
    tuple
        The numbers, and the center of the bounds in the same scale.
    """
    position = [field["id"] for field in study["fields"]].index(term["field"])
    definition = study["fields"][position]
    unit = 10 ** definition["decimals"]
    values = np.array(
        [np.nan if row[position] is None else row[position] for row in rows["values"]], dtype=float
    )
    bounds = np.array([definition["min"], definition["max"]], dtype=float)
    if term["transform"] == "log":
        return np.log(values / unit), float(np.log(bounds / unit).mean())
    return values / unit, float(bounds.mean() / unit)


def design(study: Json, rows: pd.DataFrame, model: Json) -> tuple[Matrix, Matrix, Matrix, Matrix]:
    """Build the pooled matrix of a model.

    Parameters
    ----------
    study
        The definition.
    rows
        The pooled rows.
    model
        The result of Federated Guild. Only its choice of visible categories is used.

    Returns
    -------
    tuple
        The columns, the target, the organization of each row, and the centers of the columns and the target.
    """
    definition = study["analysis"]
    first, last = (pd.Period(study[name]) for name in ("first_period", "last_period"))
    rows = rows[rows["period"] < (last - first).n + 1 - definition["test_periods"]]
    target, target_center = transformed(study, rows, definition["target"])
    numbers = [transformed(study, rows, it) for it in definition["features"] if it["kind"] == "number"]
    complete = np.isfinite(np.column_stack([target, *(values for values, _ in numbers)])).all(axis=1)
    columns = [values for values, _ in numbers]
    centers = [center for _, center in numbers]
    groups = [it for it in definition["features"] if it["kind"] != "number"]
    for feature, visible in zip(groups, model["selection"]["categories"], strict=True):
        if visible is None:
            continue
        if feature["kind"] == "season":
            category = rows["season"].to_numpy()
        else:
            segment = [segment["id"] for segment in study["segments"]].index(feature["segment"])
            category = np.array([levels[segment] for levels in rows["levels"]])
        complete &= np.isin(category, visible)
        columns += [(category == level).astype(float) for level in visible[1:]]
        centers += [0.0] * (len(visible) - 1)
    organization = rows["organization"].to_numpy()
    count = pd.Series(complete).groupby(organization).transform("sum").to_numpy()
    used = complete & (count >= max(study["rules"]["min_rows"], 2))
    return (
        np.column_stack(columns)[used],
        target[used],
        organization[used],
        np.array([*centers, target_center]),
    )


def choose_penalty(x: Matrix, y: Matrix, levels: int) -> float:
    """Find the penalty with generalized cross-validation, from the complete matrix of influence.

    Parameters
    ----------
    x
        The columns, around their averages and with a variance of one.
    y
        The target, around its averages.
    levels
        How many averages were subtracted.

    Returns
    -------
    float
        The penalty for each row.
    """
    count = len(y)
    errors = []
    for penalty in PENALTIES:
        influence = x @ np.linalg.solve(x.T @ x + penalty * count * np.eye(x.shape[1]), x.T)
        residual = y - influence @ y
        freedom = np.trace(influence) + levels
        errors.append((residual @ residual / count) / (1 - freedom / count) ** 2)
    return PENALTIES[int(np.argmin(errors))]


def check_model(study: Json, rows: pd.DataFrame, model: Json, report: Report) -> None:
    """Compare a model.

    Parameters
    ----------
    study
        The definition.
    rows
        The pooled rows.
    model
        The result of Federated Guild.
    report
        Where the differences go.
    """
    x, y, organization, centers = design(study, rows, model)
    effects = study["analysis"]["organization_effects"]
    report.equal("organizations", model["organizations"], len(np.unique(organization)))
    report.equal("rows", model["rows"], len(y))
    report.equal("columns", len(model["coefficients"]), x.shape[1])
    groups = pd.get_dummies(organization).to_numpy(dtype=float) if effects else np.ones((len(y), 1))
    found = np.array([coefficient["value"] for coefficient in model["coefficients"]])

    if study["analysis"]["penalty"] == "none":
        reference = sm.OLS(y, np.column_stack([x, groups])).fit()
        coefficients = reference.params[: x.shape[1]]
        errors = reference.bse[: x.shape[1]]
        deviation = float(np.sqrt(reference.scale))
    else:
        inside_x = x - groups @ np.linalg.lstsq(groups, x, rcond=None)[0]
        inside_y = y - groups @ np.linalg.lstsq(groups, y, rcond=None)[0]
        size = inside_x.std(axis=0)
        scaled = inside_x / size
        penalty = choose_penalty(scaled, inside_y, groups.shape[1])
        report.close("penalty", model["penalty"], penalty, ERROR_LIMIT, relative=True)
        alpha = penalty * len(y)
        ridge = Ridge(alpha=alpha, fit_intercept=False, solver="cholesky").fit(scaled, inside_y)
        coefficients = ridge.coef_ / size
        inverse = np.linalg.inv(scaled.T @ scaled + alpha * np.eye(x.shape[1]))
        residual = inside_y - ridge.predict(scaled)
        freedom = np.trace(inverse @ scaled.T @ scaled) + groups.shape[1]
        variance = residual @ residual / (len(y) - freedom)
        errors = np.sqrt(np.diag(inverse @ scaled.T @ scaled @ inverse) * variance) / size
        deviation = float(np.sqrt(variance))

    for mine, coefficient, error, value in zip(
        model["coefficients"], coefficients, errors, found, strict=True
    ):
        report.close("coefficient", value, coefficient, COEFFICIENT_LIMIT, relative=False)
        report.close("standard error", mine["standard_error"], error, ERROR_LIMIT, relative=True)
    report.close("residual", model["residual_deviation"], deviation, ERROR_LIMIT, relative=True)
    if not effects:
        intercept = (y.mean() - centers[-1]) - (x.mean(axis=0) - centers[:-1]) @ coefficients
        report.close("intercept", model["intercept"], intercept, COEFFICIENT_LIMIT, relative=False)


def main() -> int:
    """Compare every case.

    Returns
    -------
    int
        The exit code of the program.
    """
    cases: list[Json] = json.load(sys.stdin)
    failed = 0
    for case in cases:
        report = Report()
        rows = pd.DataFrame(case["rows"])
        result = case["outcome"]["result"]
        if case["outcome"]["kind"] == "benchmark":
            check_comparison(case["study"], rows, result, report)
        else:
            check_model(case["study"], rows, result, report)
        numbers = ", ".join(f"{name} {difference:.1e}" for name, difference in report.differences.items())
        state = "FAILED" if report.problems else "ok"
        print(f"{state}: {case['name']} ({len(rows)} rows). Largest differences: {numbers}")
        for problem in report.problems[:10]:
            print(f"  {problem}")
        failed += bool(report.problems)
    if failed or not cases:
        print(f"{failed} of {len(cases)} cases failed")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
