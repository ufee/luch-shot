# Luch

[English](README.md) · **Русский**

Маленький скриншотер для Windows: **PrtScn**, выделить область, **Enter** — в буфер обмена, **Ctrl S** — PNG в «Загрузки».

Выделение будто подсвечено лучом: узкий конус света приходит из ближайшего верхнего угла экрана, чуть раскрывает затемнение и гаснет за выделением.

![Luch: выделенная область под лучом, панель действий под ней](docs/screenshot.png)

> **Статус:** Windows 10 и 11, x64. Инструменты рисования (стрелка, карандаш, прямоугольник, текст) видны в панели, но пока неактивны.

## Установка

Скачайте `Luch-v…-x64.zip` с [Releases](https://github.com/ufee/luch-shot/releases), распакуйте, например, в `%LOCALAPPDATA%\Programs\Luch` и запустите `luch.exe`. Это один exe: без установщика, служб и рантаймов. С этого момента он стартует вместе с Windows (отключается в меню трея).

Если **PrtScn** уже занят другой программой, Luch сообщит об этом и будет пробовать раз в минуту: закройте ту программу, и клавиша заработает без перезапуска.

Пока сборки не подписаны, SmartScreen может предупредить о неизвестном издателе: «Подробнее», затем «Выполнить в любом случае». В каждом выпуске лежит `SHA256SUMS.txt` с контрольными суммами файлов.

## Документация

[Руководство, горячие клавиши, настройки, архитектура](docs/README.ru.md).

## Стек

- Rust, чистый Win32 через crate [`windows`](https://crates.io/crates/windows): GDI для снимка, GDI+ для панели
- Без WebView, фреймворков и сети: release-exe около 0,6 МБ

## Разработка

Нужны Windows 10 или 11, [rustup](https://rustup.rs) и Visual Studio Build Tools с нагрузкой C++. Тулчейн задаёт `rust-toolchain.toml`.

```powershell
cargo build                # debug: target\debug\luch.exe
cargo build --release      # release: target\release\luch.exe
cargo clippy --all-targets --locked -- -D warnings
pwsh -File scripts\e2e.ps1 # сквозной тест на реальном рабочем столе
```

Тег `v<версия>` (должен совпадать с версией в `Cargo.toml`) собирает zip в GitHub Actions и открывает черновик выпуска; порядок шагов — в [docs/development.ru.md](docs/development.ru.md#релиз). Перед правкой прочитайте [CONTRIBUTING.md](CONTRIBUTING.md), об уязвимости сообщайте по [SECURITY.md](SECURITY.md).

## Лицензия

Исходный код распространяется по [лицензии MIT](LICENSE).

Лицензии всех crate Rust в сборке лежат в `THIRD_PARTY_LICENSES.txt` внутри zip выпуска; файл собирает [cargo-about](https://github.com/EmbarkStudios/cargo-about).

Название **Luch** и логотип (файлы в `brand/` и иконки приложения `assets/luch-*.png`) под лицензию MIT не подпадают. Использовать их в своих продуктах или форках без разрешения нельзя: если распространяете форк, переименуйте его и смените оформление.
