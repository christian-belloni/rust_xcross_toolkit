# Security policy

## Supported versions

Only the latest release receives security fixes. Pre-1.0 releases are
supported on a best-effort basis.

## Reporting a vulnerability

Please do **not** open a public issue for a security problem. Use GitHub's
private reporting instead:

1. Go to the repository's **Security** tab.
2. Click **Report a vulnerability** (GitHub Security Advisories).

Include the affected version, a minimal reproducer or description, the impact
you expect, and any suggested fix. We aim to acknowledge within three business
days, share a triage decision after investigating, and coordinate disclosure
(fixes are released before details become public).

## Scope

In scope: the Bazel rules, the `secretctl` client, the `secret_store` server,
helper tools and toolchains in this repository.

Out of scope: vulnerabilities in third-party dependencies (report them
upstream; we will bump the dependency), misconfigured deployments (for example
a secret server exposed without TLS), and findings that require an already
compromised build machine.

## Handling secrets

Never paste real certificates, keystores, API keys or tokens into an issue or
advisory. The examples use throwaway test material on purpose.
