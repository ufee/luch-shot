# Contributing

Thanks for looking. Luch is a small personal project, so a short note first saves both of us time.

- **Bugs:** open an issue with the version (file properties of `luch.exe` or the release name), your Windows version and display scale, what you did and what you saw. The log `%LOCALAPPDATA%\Luch\luch.log` often has the reason; remove user names and paths before pasting it.
- **Changes:** open an issue before a larger pull request, so we agree on the approach. Small fixes can go straight to a pull request.
- **Security issues:** never in a public issue, see [SECURITY.md](SECURITY.md).

## Before a pull request

```powershell
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
pwsh -File scripts\e2e.ps1   # if you touched the overlay, panel or palette
```

CI runs the same checks, except the end-to-end test, and a secret scan. Comments in code are in English. Tray notifications are in Russian for now.

By sending a pull request you agree that your change is released under the [MIT License](LICENSE).
