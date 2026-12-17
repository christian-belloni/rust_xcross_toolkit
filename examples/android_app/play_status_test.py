import json
import sys

with open(sys.argv[1]) as status_file:
    report = json.load(status_file)

assert report["store"] == "play", report
assert report["identity"] == "com.example.helloworld", report
assert report["artifact"]["kind"] == "aab", report
assert report["latest_build"] is None, report
assert report["latest_review"] is None, report
assert report["latest_release"] is None, report
assert report["compatibility"] == [], report

print("Play status OK")
