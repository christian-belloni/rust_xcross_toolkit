import json
import sys

with open(sys.argv[1]) as status_file:
    report = json.load(status_file)

assert report["store"] == "appstore", report
assert report["identity"] == "com.example.helloworld", report
assert report["artifact"] is None, report

print("App Store status OK")
