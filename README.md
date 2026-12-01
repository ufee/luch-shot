# Luch

Минималистичный скриншот-инструмент для Windows: `PrtScn` → выделение → `Enter` (в буфер) или `Ctrl+S` (PNG в «Загрузки»).

Выделенная область будто подсвечена лучом: узкий конус света приходит из ближайшего верхнего угла экрана,
частично раскрывает затемнение и гаснет за выделением.

Собственная замена Lightshot 5.5.0.7, который на этой машине не запускается.

![Luch](design/brand/luch-logo.png)

## Статус

**MVP (этап 1) реализован.** Release-сборка — один exe ~0.6 МБ, без зависимостей.
ТЗ и критерии — [`docs/spec.md`](docs/spec.md).

## Управление

| Действие | Клавиши / мышь |
|---|---|
| Захват области | `PrtScn` или клик по значку в трее |
| Копировать в буфер | `Enter` или кнопка «копировать» |
| Сохранить PNG в «Загрузки» | `Ctrl+S` или кнопка «сохранить» |
| Отмена | `Esc`, правый клик или кнопка «закрыть» |
| Палитра цветов | свотч в панели, выбор — `1`–`9`, `0` |
| Меню трея | правый клик по значку |

![Оверлей](docs/overlay.png)

## Структура

```
src/
  main.rs        — точка входа, окна, цикл сообщений
  app.rs         — состояние, оверлей, панель, палитра, сценарии
  ui.rs          — GDI+: панель, палитра, плашка размера, иконки
  capture.rs     — GDI-снимок виртуального экрана
  clipboard.rs   — CF_DIB + PNG в буфер
  storage.rs     — сохранение PNG, имена файлов, «Загрузки»
  tray.rs        — значок и уведомления в трее
  autostart.rs   — автозапуск через HKCU\...\Run
  config.rs      — %APPDATA%\Luch\config.json
  log.rs         — %LOCALAPPDATA%\Luch\luch.log, ротация 1 МБ × 2
  winutil.rs     — DIB-буферы, границы экрана, строки
assets/          — иконка приложения и атлас иконок панели
design/          — макеты, варианты, бренд (SVG-знак, .ico, логотип)
scripts/         — генераторы ассетов, сквозной тест (e2e.ps1)
docs/spec.md     — техническое задание
```

## Сборка

Нужны два компонента (ни одного не было на машине изначально):

```powershell
winget install --id Rustlang.Rustup -e
winget install --id BrechtSanders.WinLibs.POSIX.UCRT -e   # binutils: dlltool, as, ld
```

Первый ставит тулчейн `stable-x86_64-pc-windows-gnu` (версия зафиксирована в `rust-toolchain.toml`),
второй — mingw-w64, без которого GNU-тулчейн не умеет генерировать import-библиотеки (`dlltool` требует `as.exe`).

Сборка:

```powershell
.\build.ps1            # debug
.\build.ps1 release    # release
```

Скрипт сам добавляет `%USERPROFILE%\.cargo\bin` и mingw в `PATH`. Артефакт: `target\release\luch.exe`.

## Установка

1. Скопировать `luch.exe` в `%LOCALAPPDATA%\Programs\Luch\`.
2. Запустить — автозапуск включается сам при первом старте (меняется в меню трея).
3. Если PrtScn занят другой программой (Flameshot и т. п.) — Luch покажет уведомление и будет
   повторять попытку каждую минуту; после закрытия конкурента клавиша работает без перезапуска.

## Отладка

```powershell
.\target\debug\luch.exe --preview   # отрисовать панель и палитру в panel-preview.png
.\target\debug\luch.exe --capture   # сразу открыть захват (в обход хоткея)
.\target\debug\luch.exe --beam-preview design\beam\base.png beam-check.png   # луч на готовом снимке
pwsh -File scripts\e2e.ps1          # сквозной тест: буфер, сохранение, Esc, палитра
```

Лог: `%LOCALAPPDATA%\Luch\luch.log`. Конфиг: `%APPDATA%\Luch\config.json`.

## Ограничения MVP

- Инструменты рисования (стрелка, карандаш, прямоугольник, текст) видны, но неактивны — этап 2.
- SmartScreen предупредит о неизвестном издателе: exe не подписан.
