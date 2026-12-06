<p align="center">
  <img src="brand/luch.svg" width="104" height="104" alt="Логотип Luch">
</p>

<h1 align="center">Luch</h1>

<p align="center">
  Маленький скриншотер для Windows, который подсвечивает выделение лучом.<br>
  <b>PrtScn</b> → выделить → <b>Enter</b>
</p>

<p align="center">
  <a href="https://github.com/ufee/luch-shot/releases/latest"><img alt="Последний релиз" src="https://img.shields.io/github/v/release/ufee/luch-shot?style=flat-square&label=release&color=E11D1D"></a>
  <img alt="Windows 10 и 11, x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-30343F?style=flat-square">
  <img alt="Один exe около 0,6 МБ" src="https://img.shields.io/badge/exe-0.6%20MB-30343F?style=flat-square">
  <a href="LICENSE"><img alt="Лицензия MIT" src="https://img.shields.io/badge/license-MIT-30343F?style=flat-square"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Русский</b></p>

![Luch: выделенный график под лучом, на нём нарисованы стрелка, рамка, шаги с номерами и мозаика](docs/screenshot.png)

Маленький скриншотер для Windows: **PrtScn**, выделить область, **Enter** — в буфер обмена, **Ctrl S** — PNG в «Загрузки».

Выделение будто подсвечено лучом: узкий конус света приходит из ближайшего верхнего угла экрана, чуть раскрывает затемнение и гаснет за выделением.

> **Статус:** Windows 10 и 11, x64. Инструменты рисования: стрелка, карандаш, прямоугольник, нумерация, пикселизация (блоки или размытие), текст.

## Почему Luch

- **Лёгкий.** Один exe около 0,6 МБ: без установщика, служб, рантаймов и DLL. В простое занимает около 2 МБ своей памяти и не тратит процессор.
- **Мгновенный.** Экран снимается одним кадром в момент нажатия, до появления оверлея: в снимок попадает ровно то, что было на экране. Оверлей перерисовывает только изменившееся, луч считается около 4 мс на кадр.
- **Без телеметрии.** Сетевого кода нет вовсе: ни аналитики, ни аккаунтов, ни облака, ни фоновых обновлений. Снимки остаются там, куда вы их сохранили или вставили.
- **Безопасный.** Не нужны права администратора: Luch пишет только в профиль пользователя. Открытый код на Rust, выпуски собирает GitHub Actions из тега, контрольные суммы — в `SHA256SUMS.txt`.
- **Чёткий на любом экране.** Все мониторы сразу, физические пиксели при любом масштабе; иконки панели и значок трея рисуются под DPI экрана.
- **Вставляется куда угодно.** В буфер обмена кладутся и PNG, и растр: картинка вставляется и в новые программы, и в старые.

## Установка

Скачайте `Luch-v…-x64.zip` с [Releases](https://github.com/ufee/luch-shot/releases), распакуйте, например, в `%LOCALAPPDATA%\Programs\Luch` и запустите `luch.exe`. Это один exe: без установщика, служб и рантаймов. С этого момента он стартует вместе с Windows (отключается в меню трея).

Или через [Scoop](https://scoop.sh), он же будет ставить обновления:

```powershell
scoop bucket add luch https://github.com/ufee/scoop-luch
scoop install luch/luch
```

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
