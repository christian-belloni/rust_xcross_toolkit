import sys
import zipfile

IDENTITY = "com.example.app"


def names(path):
    with zipfile.ZipFile(path) as archive:
        return set(archive.namelist()), archive.read("AppxManifest.xml").decode()


unsigned, manifest = names(sys.argv[1])
assert "AppxManifest.xml" in unsigned, unsigned
assert "[Content_Types].xml" in unsigned, unsigned
assert "AppxBlockMap.xml" in unsigned, unsigned
assert "hello.exe" in unsigned, unsigned
assert 'Name="%s"' % IDENTITY in manifest, manifest
assert 'Executable="hello.exe"' in manifest, manifest

# Signing adds AppxSignature.p7x while preserving the payload and manifest.
with zipfile.ZipFile(sys.argv[2]) as signed, zipfile.ZipFile(sys.argv[1]) as original:
    signed_names = set(signed.namelist())
    assert "AppxSignature.p7x" in signed_names, signed_names
    for entry in original.namelist():
        assert entry in signed_names, entry
    assert signed.read("AppxManifest.xml") == original.read("AppxManifest.xml")

print("MSIX contents OK")
