"""Windows packaging.

MSIX packages, MSIX bundles, App Installer files and signing. The packaging
executables come from the msix toolchain; unsigned archives are structurally
valid but need a signature to install.
"""

load(
    "//rust_xcross_toolkit/packaging/private:windows.bzl",
    _MsixDependencyInfo = "MsixDependencyInfo",
    _MsixTargetDeviceInfo = "MsixTargetDeviceInfo",
    _appinstaller = "appinstaller",
    _msix_bundle = "msix_bundle",
    _msix_dependency = "msix_dependency",
    _msix_target_device = "msix_target_device",
    _msixbundle = "msixbundle",
)

MsixDependencyInfo = _MsixDependencyInfo
MsixTargetDeviceInfo = _MsixTargetDeviceInfo
appinstaller = _appinstaller
msix_bundle = _msix_bundle
msix_dependency = _msix_dependency
msix_target_device = _msix_target_device
msixbundle = _msixbundle
