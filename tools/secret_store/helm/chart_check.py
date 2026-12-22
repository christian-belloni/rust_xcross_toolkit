#!/usr/bin/env python3
"""Checks the Helm chart against the server configuration.

The chart's `config.*` values, values.schema.json and the `Config` struct in
tools/secret_store/src/config.rs must agree, and the chart metadata must track
the module version. Run by check.sh, the release preflight and CI.
"""

import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
CHART = HERE / "secret-store"
REPOSITORY = CHART.parents[3]


def module_version():
    text = (REPOSITORY / "MODULE.bazel").read_text()
    match = re.search(r'module\([^)]*?version = "([^"]+)"', text, re.S)
    if not match:
        fail("cannot find the module version in MODULE.bazel")
    return match.group(1)


def chart_metadata():
    metadata = {}
    for line in (CHART / "Chart.yaml").read_text().splitlines():
        key, _, value = line.partition(":")
        if key in ["version", "appVersion"]:
            metadata[key] = value.strip().strip('"')
    return metadata


def config_values():
    values = {}
    inside = False
    for line in (CHART / "values.yaml").read_text().splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not line.startswith(" "):
            inside = line.rstrip() == "config:"
            continue
        if inside:
            match = re.match(r"  ([A-Za-z0-9_]+):", line)
            if match:
                values[match.group(1)] = True
    return values


def config_fields():
    text = (REPOSITORY / "tools/secret_store/src/config.rs").read_text()
    match = re.search(r"pub struct Config \{(.*?)\n\}", text, re.S)
    if not match:
        fail("cannot find the Config struct in config.rs")
    return re.findall(r"pub (\w+):", match.group(1))


def schema_config_keys():
    schema = json.loads((CHART / "values.schema.json").read_text())
    return set(schema["properties"]["config"]["properties"])


def snake(name):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()


FAILURES = []


def fail(message):
    FAILURES.append(message)


def main():
    version = module_version()
    metadata = chart_metadata()
    if metadata.get("appVersion") != version:
        fail(
            "Chart.yaml appVersion is %r, the module is %r"
            % (metadata.get("appVersion"), version)
        )
    if not re.fullmatch(r"\d+\.\d+\.\d+", metadata.get("version", "")):
        fail("Chart.yaml version %r is not semver" % metadata.get("version"))

    values = config_values()
    fields = config_fields()
    from_values = {snake(key) for key in values}
    if from_values != set(fields):
        fail(
            "chart config values %s do not match Config fields %s"
            % (sorted(from_values), sorted(fields))
        )

    schema = schema_config_keys()
    if schema != set(values):
        fail(
            "values.schema.json config keys %s do not match values.yaml %s"
            % (sorted(schema), sorted(values))
        )

    if FAILURES:
        for message in FAILURES:
            print("error: " + message, file=sys.stderr)
        return 1
    print("chart OK: appVersion %s, %d config values" % (version, len(values)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
