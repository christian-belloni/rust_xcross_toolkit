import hashlib
import json
import sys

with open(sys.argv[1]) as plan_file:
    plan = json.load(plan_file)

assert plan["store"] == "appstore", plan
assert plan["artifact"]["kind"] == "pkg", plan
assert plan["settings"] == {"bundle_id": "com.example.helloworld"}, plan

with open(sys.argv[2], "rb") as artifact:
    data = artifact.read()
assert plan["artifact"]["sha256"] == hashlib.sha256(data).hexdigest(), plan
assert plan["artifact"]["size"] == len(data), plan

print("macOS App Store plan OK")
