# Security Policy

## Supported versions

Only the latest released version of `ctok-rs` receives security fixes.

## Reporting a vulnerability

Please report security vulnerabilities privately through the GitHub Security Advisories page for `StevenTran0410/ctok-rs` rather than opening a public issue.

## Scope note

`ctok-rs` processes untrusted input strings in memory and performs no network requests or runtime filesystem I/O (vocabularies and Unicode tables are embedded at compile time).
