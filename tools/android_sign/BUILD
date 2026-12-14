load("@rules_java//java:defs.bzl", "java_binary")

java_binary(
    name = "aab_sign",
    srcs = ["AabSign.java"],
    jvm_flags = ["--add-modules=jdk.jartool"],
    main_class = "AabSign",
    visibility = ["//visibility:public"],
)
