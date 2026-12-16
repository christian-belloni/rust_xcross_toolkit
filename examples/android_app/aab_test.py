import os
import sys
import zipfile

with zipfile.ZipFile(sys.argv[1]) as aab:
    names = set(aab.namelist())
    assert "BundleConfig.pb" in names, names
    assert "base/manifest/AndroidManifest.xml" in names, names
    assert any(name.startswith("base/dex/") for name in names), names
    assert any(name.startswith("base/lib/") and name.endswith(".so") for name in names), names

with zipfile.ZipFile(sys.argv[2]) as apk:
    assert "AndroidManifest.xml" in apk.namelist()

deploy_script = sys.argv[3]
assert os.path.isfile(deploy_script), deploy_script
assert os.access(deploy_script, os.X_OK), deploy_script
with open(deploy_script) as f:
    assert "bundletool" in f.read(), deploy_script

# apksigner produces a v1 signature plus the v2 APK Signing Block.
signed_apk = sys.argv[4]
data = open(signed_apk, "rb").read()
assert b"APK Sig Block 42" in data, signed_apk
with zipfile.ZipFile(signed_apk) as apk:
    assert any(
        name.startswith("META-INF/") and name.endswith((".RSA", ".DSA", ".EC"))
        for name in apk.namelist()
    ), apk.namelist()

# The AAB is jar-signed (both the short and long key aliases).
for signed in sys.argv[5:]:
    with zipfile.ZipFile(signed) as aab:
        assert any(
            name.startswith("META-INF/") and name.endswith(".SF")
            for name in aab.namelist()
        ), aab.namelist()

print("Android package contents OK")
