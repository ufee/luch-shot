# Security

Luch sees everything on the screen and puts it on the clipboard and on disk, so please report a vulnerability privately.

## Reporting

Use [Report a vulnerability](https://github.com/ufee/luch-shot/security/advisories/new) on GitHub (Security → Advisories). Only the maintainer sees the report. Do not open a public issue.

Include the version, what an attacker can do and the steps to reproduce. You get an answer within a week; a fix goes into a patch release, and the advisory is published with credit to you unless you prefer otherwise.

## Supported versions

Only the latest release gets security fixes.

## Scope

In scope: the app, where it writes screenshots, the config and the log, how it registers autostart, the release workflow and the zip it publishes. Out of scope: vulnerabilities in Windows itself, other programs that read the clipboard, and attacks that need full control of the user's account on the computer already.
