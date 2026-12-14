<!-- Generated with Stardoc: http://skydoc.bazel.build -->

Apple packaging adapters.

`rules_apple` already builds, signs and archives the `.ipa`; these rules only
normalize the outputs into `AppPackageInfo`.

<a id="ios_package"></a>

## ios_package

<pre>
load("@rust_xcross_toolkit//rust_xcross_toolkit/deploy/apple:packaging.bzl", "ios_package")

ios_package(<a href="#ios_package-name">name</a>, <a href="#ios_package-application">application</a>, <a href="#ios_package-dsyms">dsyms</a>, <a href="#ios_package-verify">verify</a>)
</pre>

Exposes the signed IPA from ios_application as AppPackageInfo.

**ATTRIBUTES**


| Name  | Description | Type | Mandatory | Default |
| :------------- | :------------- | :------------- | :------------- | :------------- |
| <a id="ios_package-name"></a>name |  A unique name for this target.   | <a href="https://bazel.build/concepts/labels#target-names">Name</a> | required |  |
| <a id="ios_package-application"></a>application |  ios_application target.   | <a href="https://bazel.build/concepts/labels">Label</a> | required |  |
| <a id="ios_package-dsyms"></a>dsyms |  Expose the dSYM archive in the dsyms output group.   | Boolean | optional |  `False`  |
| <a id="ios_package-verify"></a>verify |  Verify the IPA structure as part of the build.   | Boolean | optional |  `True`  |


