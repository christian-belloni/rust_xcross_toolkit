<!-- Generated with Stardoc: http://skydoc.bazel.build -->

MSIX bundle packaging.

A bundle (.msixbundle) groups architecture-specific MSIX packages into one
distribution artifact. Unsigned, like the individual packages.

<a id="msixbundle"></a>

## msixbundle

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/windows:msixbundle.bzl", "msixbundle")

msixbundle(<a href="#msixbundle-name">name</a>, <a href="#msixbundle-packages">packages</a>)
</pre>

Groups architecture-specific MSIX packages into an unsigned MSIX bundle.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="msixbundle-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="msixbundle-packages"></a>packages |  MSIX packages (same identity, publisher and version).   | <a href="https://bazel.build/concepts/labels">List of labels</a> | required |  |


