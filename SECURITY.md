# Security Policy

## Local-First Security Model

**ECLocalCRM** is a local-first, privacy-first desktop application:
- All SQLite databases, document templates, and compiled `.docx` / `.pdf` artifacts remain strictly on the local machine.
- Zero telemetry or background phone-home network calls; offline by default, with network access used only for optional, user-initiated LibreOffice Portable downloads (SHA-256 verified) and Domain/SSL expiry probes.
- The embedded local API (`127.0.0.1:3721`) binds exclusively to the loopback interface, enforces strict origin validation against cross-site browser requests, and supports bearer token authentication via `EC_CRM_API_TOKEN`.
- Integration credentials are stored in the native OS Credential Manager (`CredWriteW` on Windows) rather than plaintext configuration files or command-line arguments.

## Supported Versions

| Version | Supported          |
| ------- | ------------------ |
| 1.0.x   | :white_check_mark: |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Instead, please report security issues privately via GitHub Security Advisories on this repository or by emailing `security@ecitsystem.com`. Include:
1. A description of the vulnerability and its potential impact.
2. Steps or proof-of-concept to reproduce the issue.
3. Affected crate/module (`ec-core`, `ec-cli`, `src-tauri`, or `frontend`).

We aim to acknowledge reports within 72 hours and provide a remediation timeline after triage.
