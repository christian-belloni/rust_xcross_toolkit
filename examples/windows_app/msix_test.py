import base64
import hashlib
import struct
import sys
import xml.etree.ElementTree as ET
import zipfile

BLOCK = 65536
NS = {"bm": "http://schemas.microsoft.com/appx/2010/blockmap"}


def check_archive(path, identity):
    with zipfile.ZipFile(path) as archive:
        names = set(archive.namelist())
        assert "AppxManifest.xml" in names, names
        assert "[Content_Types].xml" in names, names
        assert "AppxBlockMap.xml" in names, names
        assert "hello.exe" in names, names

        manifest = archive.read("AppxManifest.xml").decode()
        assert 'Name="%s"' % identity in manifest, manifest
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
            actual = [
                base64.b64decode(block.get("Hash"))
                for block in entry.findall("bm:Block", NS)
            ]
            assert actual == expected, name

        return manifest


def manifest_of(path):
    with zipfile.ZipFile(path) as archive:
        return archive.read("AppxManifest.xml").decode()


full = check_archive(sys.argv[1], "com.example.hello")
assert 'IgnorableNamespaces="uap rescap"' in full, full
assert "xmlns:rescap=" in full, full
assert '<rescap:Capability Name="runFullTrust" />' in full, full
assert '<Capability Name="internetClient" />' in full, full
assert '<rescap:Capability Name="unvirtualizedResources" />' in full, full
assert 'EntryPoint="Windows.FullTrustApplication"' in full, full
assert 'BackgroundColor="#0078D4"' in full, full
assert 'AppListEntry="none"' in full, full
assert '<uap:SplashScreen Image="Assets\\SplashScreen.png" />' in full, full
assert '<uap:DefaultTile Wide310x150Logo="Assets\\Wide310x150Logo.png" />' in full, full
assert "windows.protocol" in full, full
assert "windows.appService" in full, full
assert '<PackageDependency Name="Microsoft.VCLibs.140.00"' in full, full
assert 'MinVersion="10.0.19041.0"' in full, full
assert '<Resource Language="fr-FR" />' in full, full

minimal = check_archive(sys.argv[2], "com.example.hello.minimal")
assert "runFullTrust" not in minimal, minimal
assert 'EntryPoint="Windows.PartialTrustApplication"' in minimal, minimal

# MSIX bundle: stored children, offsets addressing their data.
with zipfile.ZipFile(sys.argv[3]) as bundle:
    names = set(bundle.namelist())
    assert "AppxMetadata/AppxBundleManifest.xml" in names, names
    assert "AppxBlockMap.xml" in names, names
    manifest = bundle.read("AppxMetadata/AppxBundleManifest.xml").decode()
    assert '<Identity Name="com.example.hello"' in manifest, manifest
    assert 'Architecture="x64"' in manifest, manifest
    assert 'Architecture="arm64"' in manifest, manifest
    for entry in [name for name in names if name.endswith(".msix")]:
        info = bundle.getinfo(entry)
        assert info.compress_type == zipfile.ZIP_STORED, entry
        bundle.fp.seek(info.header_offset)
        header = bundle.fp.read(30)
        name_len, extra_len = struct.unpack("<2H", header[26:30])
        offset = info.header_offset + 30 + name_len + extra_len
        assert 'Offset="%d"' % offset in manifest, (entry, offset)
        assert 'Size="%d"' % info.file_size in manifest, (entry, info.file_size)

# App Installer
appinstaller = open(sys.argv[4]).read()
assert '<MainPackage Name="com.example.hello"' in appinstaller, appinstaller
assert 'Uri="https://example.com/hello.msix"' in appinstaller, appinstaller

# Framework and resource packages omit the application element.
framework = manifest_of(sys.argv[5])
assert "<Framework>true</Framework>" in framework, framework
assert "<Applications>" not in framework, framework

resource = manifest_of(sys.argv[6])
assert "<ResourcePackage>true</ResourcePackage>" in resource, resource
assert "<Applications>" not in resource, resource

# Signing adds AppxSignature.p7x while preserving the payload and manifest.
with zipfile.ZipFile(sys.argv[7]) as signed, zipfile.ZipFile(sys.argv[1]) as original:
    signed_names = set(signed.namelist())
    assert "AppxSignature.p7x" in signed_names, signed_names
    for entry in original.namelist():
        assert entry in signed_names, entry
    assert signed.read("AppxManifest.xml") == original.read("AppxManifest.xml")

print("MSIX contents OK")
