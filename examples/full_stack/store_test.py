"""Checks an upload plan, and optionally the matching status report.

usage: store_test.py <store> <kind> <identity> <plan.json> [<status.json>]
"""

import json
import sys

store, kind, identity, plan_path = sys.argv[1:5]

settings = {
    "appstore": {"bundle_id": identity},
    "play": {"package_name": identity, "track": "internal"},
    "windows": {"application_id": "app-1", "identity": identity},
}[store]

with open(plan_path) as plan_file:
    plan = json.load(plan_file)
assert plan["store"] == store, plan
assert plan["artifact"]["kind"] == kind, plan
for key, value in settings.items():
    assert plan["settings"][key] == value, plan

if len(sys.argv) > 5:
    with open(sys.argv[5]) as status_file:
        report = json.load(status_file)
    assert report["store"] == store, report
    assert report["identity"] == identity, report
    # Status never builds the artifact; it only reads providers.
    assert report["artifact"] is None, report
    assert report["latest_build"] is None, report
    assert report["latest_review"] is None, report
    assert report["latest_release"] is None, report

print("%s store plan OK" % store)
