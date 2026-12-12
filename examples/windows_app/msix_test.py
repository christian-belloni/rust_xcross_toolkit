import sys
import zipfile

path = sys.argv[1]

with zipfile.ZipFile(path) as archive:
    names = set(archive.namelist())

    assert "AppxManifest.xml" in names, names
    assert "[Content_Types].xml" in names, names
    assert "hello.exe" in names, names

    manifest = archive.read("AppxManifest.xml").decode()
    assert 'Name="com.example.hello"' in manifest, manifest
    assert 'Version="1.0.0.0"' in manifest, manifest
    assert 'Executable="hello.exe"' in manifest, manifest

    for asset in [
        "Assets/StoreLogo.png",
        "Assets/Square44x44Logo.png",
        "Assets/Square150x150Logo.png",
    ]:
        assert asset in names, names

    content_types = archive.read("[Content_Types].xml").decode()
    assert 'PartName="/AppxManifest.xml"' in content_types, content_types

print("MSIX contents OK")
