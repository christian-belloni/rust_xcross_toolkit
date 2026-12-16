import hashlib
import json
import sys

with open(sys.argv[1]) as plan_file:
    plan = json.load(plan_file)

assert plan["store"] == "play", plan
assert plan["artifact"]["kind"] == "aab", plan
assert plan["settings"]["package_name"] == "com.example.helloworld", plan
assert plan["settings"]["track"] == "internal", plan

with open(sys.argv[2], "rb") as artifact:
    data = artifact.read()
assert plan["artifact"]["sha256"] == hashlib.sha256(data).hexdigest(), plan
assert plan["artifact"]["size"] == len(data), plan

print("Play upload plan OK")
