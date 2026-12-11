# API 1

Клиент вызывает анонимный HTTPS-адрес Apps Script /exec. GET возвращает JSON с ok и version. POST принимает JSON. Во всех POST передаются version, action, nickname и secret. Ключ передаётся в теле, а вывод диагностических ошибок ограничен кодами ответа.

| Действие | Поля | Ответ |
| --- | --- | --- |
| register | server | owner, nickname, server |
| authenticate | | owner, nickname, server |
| push | batch, changes | revision или список conflicts |
| pull | after | cursor, more, batches |

Элемент changes включает entity, id, base, deleted и data. Финансовые суммы клиент сериализует как десятичные строки. Ревизия прикреплена к одной зафиксированной строке пакета. UUID пакета повторно используется после сетевой ошибки. По тому же UUID принимается тот же пакет. Несовпадение base с ревизией объекта возвращает конфликт с двумя версиями. Ответ pull содержит изменения только авторизованного владельца.

Apps Script возвращает прикладные ошибки в JSON с ok=false и error. Прокси Google может вернуть перенаправление на форму входа, если веб-приложение недоступно без Google-аккаунта. См. [GOOGLE_SETUP.md](GOOGLE_SETUP.md).
