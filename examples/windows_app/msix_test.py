import base64
import hashlib
import struct
import sys
import xml.etree.ElementTree as ET
import zipfile

BLOCK = 65536
NS = {"bm": "http://schemas.microsoft.com/appx/2010/blockmap"}

path = sys.argv[1]

with zipfile.ZipFile(path) as archive:
    names = set(archive.namelist())
    assert "AppxManifest.xml" in names, names
    assert "[Content_Types].xml" in names, names
    assert "AppxBlockMap.xml" in names, names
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

    block_map = ET.fromstring(archive.read("AppxBlockMap.xml"))
    entries = block_map.findall("bm:File", NS)
    mapped = {entry.get("Name") for entry in entries}
    assert "AppxBlockMap.xml" not in mapped, mapped
    assert mapped == names - {"AppxBlockMap.xml"}, (mapped, names)

    for entry in entries:
        name = entry.get("Name")
        data = archive.read(name)
        assert int(entry.get("Size")) == len(data), name

        info = archive.getinfo(name)
        archive.fp.seek(info.header_offset)
        header = archive.fp.read(30)
        name_len, extra_len = struct.unpack("<2H", header[26:30])
        assert int(entry.get("LfhSize")) == 30 + name_len + extra_len, name

        expected = [
            hashlib.sha256(data[offset : offset + BLOCK]).digest()
            for offset in range(0, len(data), BLOCK)
        ]
        actual = [base64.b64decode(block.get("Hash")) for block in entry.findall("bm:Block", NS)]
        assert actual == expected, name

print("MSIX contents OK")
