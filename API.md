# API 1

Клиент вызывает анонимный HTTPS-адрес Apps Script /exec. GET возвращает JSON с ok и version. POST принимает JSON. Во всех POST передаются version, action, nickname и secret. Ключ передаётся в теле, а вывод диагностических ошибок ограничен кодами ответа.

| Действие | Поля | Ответ |
| --- | --- | --- |
| register | server | owner, nickname, server |
| authenticate | | owner, nickname, server |
| push | batch, changes | revision или список conflicts |
| pull | after | cursor, more, batches |
| profile_server | server | owner, server |
| rotate_key | next_secret | owner |
| privacy_get | | options |
| privacy_set | options | options |
| players | server, offset | players, more |
| rankings | metric, period, server, offset | players, more |
| image_put | id, data (JPEG, Base64) | ok |
| image_get | id | data (JPEG, Base64) |
| public_goal_image | player (ник), goal (UUID) | data (JPEG, Base64) |

Элемент changes включает entity, id, base, deleted и data. Финансовые суммы клиент сериализует как десятичные строки. Ревизия прикреплена к одной зафиксированной строке пакета. UUID пакета повторно используется после сетевой ошибки. По тому же UUID принимается тот же пакет. Несовпадение base с ревизией объекта возвращает конфликт с двумя версиями. Ответ pull содержит изменения только авторизованного владельца.

Apps Script возвращает прикладные ошибки в JSON с ok=false и error. Прокси Google может вернуть перенаправление на форму входа, если веб-приложение недоступно без Google-аккаунта. См. [GOOGLE_SETUP.md](GOOGLE_SETUP.md).

Сервер читает до 30 строк журнала за страницу и выдаёт до 50 игроков за страницу. Пакет вмещает до 100 изменений, а сериализованные изменения ограничены 45 000 символами. Лимит JPEG составляет 1 МиБ. Данные фото передаются в теле HTTPS-запроса и хранятся в Drive. Доступ к публичному фото проверяется по владельцу цели и идентификатору конкретного разрешённого вложения.

Публичные числа сериализуются десятичными строками. Каталог может возвращать `goals`, `last_work` и `last_sync` с учётом выбранной видимости. `last_sync` обозначает дату последнего зафиксированного пакета. Ограничитель возвращает `quota`, а занятый LockService возвращает `busy`. Клиент повторяет запрос после задержки.
