# Разработка

[English](development.md) · **Русский**

## Что нужно

- Windows 10 или 11, x64
- [rustup](https://rustup.rs); `rust-toolchain.toml` при первой сборке поставит stable с Clippy и rustfmt
- Visual Studio Build Tools с нагрузкой «Разработка классических приложений на C++» (компоновщик MSVC)

`.cargo/config.toml` линкует рантайм C статически, поэтому exe работает на чистой Windows без VC++ Redistributable.

## Команды

```powershell
cargo build                # debug: target\debug\luch.exe
cargo build --release      # release: target\release\luch.exe
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Отладочные режимы

```powershell
target\debug\luch.exe --capture                          # сразу открыть оверлей, без горячей клавиши
target\debug\luch.exe --preview                          # отрисовать панель и палитру в panel-preview.png
target\debug\luch.exe --beam-preview shot.png beam.png   # нарисовать луч поверх любого скриншота
```

Лог — `%LOCALAPPDATA%\Luch\luch.log`, в нём есть время кадра каждого захвата.

## Сквозной тест

`pwsh -File scripts\e2e.ps1` запускает `target\debug\luch.exe`, управляет мышью и клавиатурой на реальном рабочем столе и проверяет копирование, сохранение, отмену и палитру. Нужна разблокированная сессия; пока он идёт, мышь не трогайте. В CI он не запускается.

## Ассеты

`scripts/logo_final.py` рисует знак в `brand/` и значки трея в `assets/luch-*.png`; `build.rs` вшивает `brand/luch.ico` в `luch.exe` как его значок. Ему нужен Python 3 с Pillow, запускается из любой папки. Иконки панели — код (`draw_icon` в `ui.rs`); `luch.exe --preview` показывает их в 100%, 150% и 200%.

## Соглашения

- Комментарии в коде — на английском.
- Уведомления трея пока на русском, прямо в коде.
- Зависимости закреплены в `Cargo.lock`; `--locked` везде.
- Изменения — через pull request; см. [CONTRIBUTING.md](../CONTRIBUTING.md).

## CI

Каждый push в `main` и каждый pull request запускают:

1. Проверку на секреты.
2. rustfmt, Clippy и тесты на Windows.

## Релиз

1. Поставьте версию в `Cargo.toml` (тег сверяется с ней) и выполните `cargo check`, чтобы обновить `Cargo.lock`.
2. Добавьте в `CHANGELOG.md` раздел `## v<версия>` (конечный `.0` отбрасывается: `## v26.12`). Он станет текстом выпуска; без него сборка упадёт.
3. Запушьте тег `v<версия>`. Тег, не совпадающий с версией, роняет сборку.
4. GitHub Actions собирает с чистого состояния (без кешей) и открывает черновик выпуска с файлами:
   - `Luch-v<версия>-x64.zip`: `Luch\luch.exe`, `LICENSE.txt`, `THIRD_PARTY_LICENSES.txt` (`scripts/package.ps1`);
   - `SHA256SUMS.txt`.
5. Проверьте черновик и опубликуйте.

`THIRD_PARTY_LICENSES.txt` собирает [cargo-about](https://github.com/EmbarkStudios/cargo-about) по `scripts/about.toml` и `scripts/about.hbs`. Crate под лицензией, которой нет в `scripts/about.toml`, роняет сборку: проверьте лицензию и добавьте её туда.
