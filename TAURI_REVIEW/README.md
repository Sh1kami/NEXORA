# NEXORA 0.3.0 — нативный интерфейс Tauri

Снимки получены в WebView2 из исполняемого файла NEXORA на отдельном рабочем столе Win32. Данные созданы тестом во временной SQLite. Нативная программа использовала те же команды Rust, что использует обычный клиент. [Сценарий проверки](../packaging/tauri_native_test.py)

## Сравнение режимов

Одна база Phoenix и один профиль Shikami QA. Для обоих кадров область приложения составляет 1280 × 800 пикселей при стандартном DPI. В базе есть счета, несколько целей, журнал за семь дней, две позиции на складе и приостановленная сессия фарма.

- [Простой режим](windows/24-mode-simple.png)
- [Расширенный режим](windows/25-mode-advanced.png)

## Первый запуск

[Экран по референсу пользователя](windows/01-onboarding.png) · [Восстановление профиля](windows/02-recover-profile.png) · [Открытие существующей базы 0.2.0](windows/20-upgrade.png)

## Рабочие экраны и окна

| Экран | Снимок Tauri | Референс V5 |
| --- | --- | --- |
| Сегодня | [Снимок](windows/03-today.png) | [Кадр 01](../DESIGN_REVIEW/reference/01.png) |
| Перекуп | [Снимок](windows/07-trade.png) | [Кадр 02](../DESIGN_REVIEW/reference/02.png) |
| Быстрое меню | [Снимок](windows/22-quick-menu.png) | [Кадр 03](../DESIGN_REVIEW/reference/03.png) |
| Цели | [Снимок](windows/08-goals.png) | [Кадр 07](../DESIGN_REVIEW/reference/07.png) |
| Фарм | [Снимок](windows/09-farm.png) | [Кадр 08](../DESIGN_REVIEW/reference/08.png) |
| Счета | [Снимок](windows/10-accounts.png) | [Кадр 09](../DESIGN_REVIEW/reference/09.png) |
| История | [Снимок](windows/06-history.png) | [Кадр 10](../DESIGN_REVIEW/reference/10.png) |
| Продажа | [Снимок с расчётом FIFO](windows/04-sale.png) | [Кадр 12](../DESIGN_REVIEW/reference/12.png) |
| Сверка нескольких счетов | [Снимок](windows/23-reconcile.png) | [Кадр 13 с одним счётом](../DESIGN_REVIEW/reference/13.png) |
| Склад | [Снимок частичной продажи](windows/05-stock.png) | |
| Доходы и расходы | [Доходы](windows/11-income.png) · [Расходы](windows/12-expense.png) | |
| Аренда и аналитика | [Аренда](windows/13-rentals.png) · [Аналитика](windows/14-analytics.png) | |
| Игроки и рейтинги | [Игроки](windows/15-players.png) · [Рейтинги](windows/16-rankings.png) | |
| Достижения и виджеты | [Достижения](windows/17-achievements.png) · [Виджеты](windows/18-widgets.png) · [Окно баланса](windows/21-widget-balance.png) | |
| Настройки | [Снимок](windows/19-settings.png) | |

Снимки включают локальные пустые состояния для разделов без тестовых данных. Кадры показывают CSS-компоновку и состояние Rust. Эффект Acrylic вокруг родного окна зависит от системных настроек и композиции Windows.

[Утверждённые референсы V5](../DESIGN_REVIEW/README.md) · [Дизайн-система](../docs/DESIGN.md) · [Тестирование](../TESTING.md)
