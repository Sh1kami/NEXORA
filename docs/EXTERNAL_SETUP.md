# Подключение Google и Cloudflare для NEXORA

Эти шаги выполняет владелец проектов. Начните с отдельного тестового аккаунта и профилей с префиксом `NEXORA_QA_`. Настройка не требует активации платных тарифов.

## 1. Google Apps Script и облачный никнейм

### Отдельное развёртывание для интеграционных тестов

1. В [Google Таблицах](https://sheets.google.com/) создайте отдельную QA-таблицу с той же схемой и только синтетическими данными. Проверьте её идентификатор в адресе и откройте связанный редактор через **Расширения → Apps Script**.
2. В редакторе QA убедитесь, что открыли отдельный проект. В **Настройки проекта → Свойства скрипта** проверьте `DATABASE_ID` и `IMAGE_FOLDER_ID`. Если свойства копии указывают на рабочие ресурсы, удалите `DATABASE_ID`, `IMAGE_FOLDER_ID`, `NEXORA_IMAGE_STORAGE_DB` и `NEXORA_IMAGE_FOLDER_CANDIDATE_ID` только в QA-проекте перед инициализацией. Сохраните текущие [Code.gs](../cloud/Code.gs) и [appsscript.json](../cloud/appsscript.json). Запустите `initialize`, затем явно подготовьте одну отдельную закрытую QA-папку с маркером этой базы и выберите её ID по [инструкции хранения фотографий](GOOGLE_SETUP.md#единое-место-хранения-фотографий); выполните `initializeImageStorage`. Папка автоматически не создаётся.
3. В QA-проекте выберите **Deploy → New deployment → Web app**, запуск от владельца и доступ **Anyone**. Для тестов передайте адрес `/exec` этого отдельного развёртывания. Убедитесь, что он отличается от рабочего адреса. Тесты создают отдельные записи с префиксом `NEXORA_QA_`. [Развёртывания Apps Script](https://developers.google.com/apps-script/concepts/deployments)

### Рабочее развёртывание

1. В [списке проектов Google Apps Script](https://script.google.com/home/projects) откройте проект, обслуживающий [текущий адрес NEXORA](https://script.google.com/macros/s/AKfycbwraQO7qSZgKQ3mALYxuSogJxFd8di7mVswyZKH_e9MuaGAmmrALc_19LkA6EcJNvas-Q/exec).
2. Откройте связанные таблицу и папку фотографий. Сделайте резервную копию перед изменением версии. Сохраните текущие идентификаторы и свойства скрипта.
3. Обновите [Code.gs](../cloud/Code.gs) и [appsscript.json](../cloud/appsscript.json). Манифест доступен после включения его отображения в настройках проекта. Сохраните проект. Выполните `initialize` в редакторе, чтобы добавить столбец последней активности без удаления данных. Проверьте выполнение на отдельной копии таблицы.
4. Выберите **Deploy → Manage deployments**. Откройте существующее рабочее развёртывание на редактирование, выберите **New version** и сохраните. Тот же объект развёртывания сохраняет адрес `/exec`. [Инструкция Google](https://developers.google.com/apps-script/concepts/deployments)
5. Откройте рабочий `/exec` для проверки доступности. [Проверка агрегированной статистики](https://script.google.com/macros/s/AKfycbwraQO7qSZgKQ3mALYxuSogJxFd8di7mVswyZKH_e9MuaGAmmrALc_19LkA6EcJNvas-Q/exec?stats=1) должна вернуть `ok`, `registered`, `online`, `window_seconds` и `checked`. Затем проверьте тестовый профиль, смену ника, синхронизацию и отсутствие QA в публичном списке. [Настройка сервера и фотографий](GOOGLE_SETUP.md)

## 2. Вход Google и восстановление доступа с личного Диска

Публичный статик персонажа доступен после развёртывания актуального `cloud/Code.gs` по существующему адресу `/exec`. Отдельная таблица и изменение колонок не нужны. Сначала проверьте действие `public_static` на QA-развёртывании. В NEXORA откройте **Настройки → Облачный профиль → Видимость профиля**, сохраните тестовый номер, найдите его в карточке игрока с выбранным сервером, затем очистите поле и сохраните снова. Профили с префиксом `NEXORA_QA_` из публичной выдачи исключены. Для сквозной проверки публичной выдачи используйте только отдельную QA-таблицу с тестовыми пользователями.

1. Откройте [Google Cloud Console](https://console.cloud.google.com/) и выберите проект NEXORA. Включите [Google Drive API](https://console.cloud.google.com/apis/library/drive.googleapis.com).
2. Настройте название NEXORA и контакт в [Branding](https://console.cloud.google.com/auth/branding). В [Audience](https://console.cloud.google.com/auth/audience) выберите внешний тип, если приложением могут пользоваться обычные аккаунты Google. В режиме Testing добавьте аккаунты для проверки. В [Data Access](https://console.cloud.google.com/auth/scopes) добавьте `openid` и `https://www.googleapis.com/auth/drive.appdata`. [Описание области доступа](https://developers.google.com/workspace/drive/api/guides/appdata)

   Для общественного выпуска владелец проверяет сведения в [политике конфиденциальности NEXORA](https://sh1kami.github.io/NEXORA/privacy.html) и указывает её в Branding вместе с главной страницей `https://sh1kami.github.io/NEXORA/` и актуальным контактным адресом. Если Google запросит подтверждение владения сайтом, используйте свойство URL prefix в [Search Console](https://search.google.com/search-console/) для указанного адреса. Добавьте полученный файл или HTML-тег в GitHub Pages. После завершения QA используйте статус Production и пройдите требуемую Google проверку бренда. `drive.appdata` относится к несекретным областям доступа и не требует полномочий на весь Google Drive. [Проверка бренда Google](https://developers.google.com/identity/verification/authentication-verification) · [Области Drive](https://developers.google.com/workspace/drive/api/guides/api-specific-auth) · [Режим Testing](https://support.google.com/cloud/answer/15549945?hl=en).
3. В [Clients](https://console.cloud.google.com/auth/clients) создайте OAuth-клиент типа **Desktop app**. Приложение использует PKCE и loopback на `127.0.0.1` со свободным портом. [Инструкция Google](https://developers.google.com/identity/protocols/oauth2/native-app)
4. В [переменных GitHub Actions](https://github.com/Sh1kami/NEXORA/settings/variables/actions) укажите ID клиента как `NEXORA_GOOGLE_CLIENT_ID`. В [секретах GitHub Actions](https://github.com/Sh1kami/NEXORA/settings/secrets/actions) добавьте значение Desktop Client Secret как `NEXORA_GOOGLE_DESKTOP_SECRET`. Значение нужно при обмене токена по протоколу Google для настольных клиентов. Оно доступно в распространяемом клиенте. Доступ к файлам ограничен папкой приложения.
5. Соберите кандидат с этими переменными. Подключите облачный профиль NEXORA и нажмите **Войти в Google для восстановления** в **Настройки → Облачный профиль**. После входа копия доступа сохраняется автоматически. На втором компьютере или с чистой тестовой базой выберите **Восстановить с Google Диска** в первом запуске и войдите в тот же аккаунт. Проверьте совпадение аккаунта NEXORA и восстановление финансов через Apps Script.
6. После поворота ключа сохраните обновлённую копию в Google Drive и проверьте её восстановление. Для общего доступа настройте публикацию согласия и пройдите проверку Google, если её потребует консоль.

В скрытом `appDataFolder` находится копия права доступа к профилю. Операции, цели, партии и фотографии по-прежнему синхронизируются через Apps Script. Локальный режим доступен без Google.

## 3. Бесплатный Cloudflare Workers AI

Для существующего развёртывания NEXORA привязка `QUOTA` и UUID базы уже сохранены в [wrangler.toml](../cloud/worker/wrangler.toml). Выполните шаги подраздела «Авторизация облачного ИИ» для перехода на защищённую генерацию.

1. Откройте [Cloudflare Dashboard](https://dash.cloudflare.com/) и проверьте тариф **Workers Free**. Бесплатный Workers AI предоставляет 10 000 нейронов в сутки на аккаунт Cloudflare со сбросом в 00:00 UTC. Код NEXORA использует модель `@cf/zai-org/glm-4.7-flash` и отдельное ограничение резервов. [Тариф Workers AI](https://developers.cloudflare.com/workers-ai/platform/pricing/) · [Модель](https://developers.cloudflare.com/workers-ai/models/glm-4.7-flash/)
2. В терминале с Node.js откройте каталог [cloud/worker](../cloud/worker) и выполните:

   ```powershell
   npx wrangler login
   npx wrangler d1 create nexora-ai-quota
   ```

3. При настройке нового проекта укажите UUID своей базы в локальной копии [wrangler.toml](../cloud/worker/wrangler.toml). При запросе CLI зарегистрируйте поддомен `workers.dev`. Примените схему и разверните Worker:

   ```powershell
   npx wrangler d1 execute nexora-ai-quota --remote --file schema.sql
   npx wrangler deploy
   ```

   Включите авторизацию генерации по следующему подразделу. [Документация D1](https://developers.cloudflare.com/d1/get-started/) · [Секреты Worker](https://developers.cloudflare.com/workers/configuration/secrets/)

4. Откройте [публичный счётчик](https://nexora-ai.nexora-shikami.workers.dev/quota). После включения авторизации он показывает `used` по счётчикам токенов модели и `reserved` для активных запросов и вызовов без подтверждённого расхода. Потребление всего аккаунта отображает Cloudflare. Базовый адрес приложения задаёт [переменная GitHub Actions](https://github.com/Sh1kami/NEXORA/settings/variables/actions) `NEXORA_AI_ENDPOINT`.
5. Для проверки импортируйте разрешённый тестовый пакет правил, выберите облачный ИИ, подтвердите отправку текста и задайте вопрос с однозначным ответом. Сопоставьте ответ с источником и убедитесь, что общий резерв изменился. Проверьте доступность локального режима при отказе Worker.

### Авторизация облачного ИИ

Для действующего Worker `nexora-ai` секрет установлен, а схема D1 применена. На компьютере владельца копия значения находится в `%LOCALAPPDATA%\NEXORA-Admin-Private\cloudflare-script-grant.key`. В GitHub Actions этот ключ не используется. Перед обновлением рабочего Apps Script завершите проверки на QA-развёртывании.

1. Для новой независимой установки создайте в менеджере паролей случайное значение из 64 строчных шестнадцатеричных знаков. Для действующего Worker возьмите существующее значение из локального приватного файла. Используйте одно значение на двух серверах.
2. Откройте [проект Apps Script](https://script.google.com/home/projects). В **Project Settings → Script properties** добавьте `NEXORA_AI_GRANT_KEY`. Обновите Code.gs и существующее развёртывание по шагам раздела 1. На рабочем `/exec` поле `ai_profile_grants` должно стать `true`.
3. Для действующей D1 NEXORA дополнение схемы уже применено. Команда `d1 execute` нужна при подключении другой базы. В каталоге `cloud/worker` сохраните то же значение как секрет Worker и разверните код:

   ```powershell
   npx wrangler d1 execute nexora-ai-quota --remote --file schema.sql
   npx wrangler secret put NEXORA_AI_GRANT_KEY
   npx wrangler deploy
   ```

4. Откройте [публичный счётчик](https://nexora-ai.nexora-shikami.workers.dev/quota), проверьте поле `available`. Вызов `/ask` без подтверждения профиля должен возвращать HTTP 401. Клиент получает одноразовое разрешение от Apps Script после проверки профиля, а Worker проверяет подпись и хеш запроса. Срок разрешения — 90 секунд. Повтор того же разрешения возвращает 409 и не резервирует квоту повторно. Ключ остаётся в свойствах Apps Script и секретах Cloudflare.

## 4. Локальный ИИ и библиотека правил

При отсутствии установленной среды кнопка **Скачать Ollama** в новом кандидате скачивает закреплённый официальный архив Windows x64, проверяет размер и SHA-256, распаковывает среду в папку текущего пользователя. Требуется не менее 6 ГБ свободного места. Уже установленная Ollama используется напрямую. Выберите модель по объёму ОЗУ, видеопамяти и свободному месту, нажмите **Скачать модель**, затем **Проверить модель**. Подбор backend запускается автоматически. Управляемая локальная среда использует `OLLAMA_NO_CLOUD=1`; для теста без сети заранее установите модель и импортируйте пакет. Путь загрузки, требования к Windows и поддержка GPU описаны в [документации Ollama](https://docs.ollama.com/windows). Модели и размеры указаны в [каталоге Qwen2.5](https://ollama.com/library/qwen2.5/tags). [Автономный режим Ollama](https://docs.ollama.com/faq#how-do-i-disable-ollamas-cloud-features)

Для сопоставимых замеров запустите `python packaging/benchmark_ollama.py <путь-к-ollama.exe> <каталог-моделей> <новый-каталог-результатов> --model qwen2.5:1.5b`. Сценарий использует установленную модель, временный локальный сервер и одинаковый запрос в каждом прогоне. В отчёте есть холодный и повторный запросы, время запуска сервера и загрузки модели, обработка контекста, время до первого токена, скорость генерации, пиковый рабочий объём RAM процессов и отчёт Ollama о VRAM модели. Сценарий отказывается стартовать при запущенной GTA. Для проверки реальных фрагментов каталога добавьте `--legal-corpus target/legal-corpus-build.json --extractive`. Приложение выбирает backend по подходящим контрольным запросам и автоматически останавливает управляемый runtime при запуске GTA.

Разрешённый локальный пакет — массив объектов с полями `server` (пустая строка для общих правил или название сервера как в NEXORA), `title`, `section`, `source` (HTTPS на официальном форуме или wiki), `text` (разрешённый текст). Повторный импорт меняет статью с тем же сервером, ссылкой и разделом и сохраняет прошлый текст в истории. Официальные ссылки доступны до импорта. Актуальность и полноту пакета проверяйте по [форуму Majestic RP](https://forum.majestic-rp.ru/).

## 5. Отчёт владельца из закрытой Google Таблицы

1. В отдельном Google Cloud проекте включите [Google Sheets API](https://console.cloud.google.com/apis/library/sheets.googleapis.com). В настройках согласия добавьте область `https://www.googleapis.com/auth/spreadsheets.readonly` и только аккаунт владельца в тестовую аудиторию.
2. Создайте отдельный клиент **Desktop app** в [Google Auth Platform](https://console.cloud.google.com/auth/clients). Скачанный JSON сохраните на компьютере владельца под именем `admin-oauth.json` рядом с приватной программой. [Документация Google](https://developers.google.com/workspace/guides/create-credentials)
3. Идентификатор закрытой таблицы находится в её адресе между `/d/` и `/edit`. Рядом с JSON клиента сохраните `admin-config.json` со значением `{"spreadsheet_id":"ИДЕНТИФИКАТОР_ТАБЛИЦЫ"}`.
4. Установите зависимости по локальному README и откройте **Облачные профили**. Авторизуйтесь аккаунтом владельца. Начните с копии таблицы. Отчёт читает профили, число сохранённых пакетов синхронизации и число фотографий через Google Sheets API. [Метод Google Sheets](https://developers.google.com/workspace/sheets/api/reference/rest/v4/spreadsheets.values/batchGet)

## 6. Проверка обязательного Google-входа и совместных целей перед стабильным выпуском

1. В отдельной QA-таблице откройте [редактор Apps Script](https://script.google.com/home/projects). Замените Code.gs и appsscript.json актуальными файлами репозитория. Запустите initialize ещё раз. Он добавит столбец Google-идентичности и листы совместных целей без удаления существующей схемы. Если привязка папки фото отсутствует, восстановите прежний ID либо явно выберите отдельную QA-папку по инструкции хранения фотографий, затем выполните initializeImageStorage.
2. В QA-проекте установите NEXORA_AI_GRANT_KEY с тем же приватным значением, которое используется действующим Worker. Запустите authorizeNexoraIdentityService в редакторе и подтвердите разрешение на внешние HTTPS-запросы. [Google UrlFetchApp](https://developers.google.com/apps-script/reference/url-fetch/url-fetch-app)
3. Установите в свойствах **QA**-скрипта NEXORA_GOOGLE_REQUIRED со значением 1. В **Deploy → Manage deployments → Edit → New version** обновите существующий веб-адрес QA. Его ответ должен содержать initialized, image_storage_initialized, ai_profile_grants, shared_goals, account_deletion и google_required со значением true.
4. В Google Cloud OAuth для клиентского проекта 719934750471 сохраните область drive.appdata и добавьте openid. Если OAuth находится в Testing, добавьте тестовые Google-аккаунты. Вход после RC3 требуется подтвердить заново. [Настройки доступа](https://console.cloud.google.com/auth/scopes) · [Тестовая аудитория](https://console.cloud.google.com/auth/audience)
5. Worker с проверкой Google ID-токенов уже развернут в проекте nexora-ai. Публичный ID клиентского OAuth указан в wrangler.toml. Worker проверяет Google RSA JWT, использует JWKS Google и проверяет HMAC-запрос от Apps Script. Для повторного развёртывания установите зависимости командой npm --prefix cloud ci, затем npx wrangler deploy --config cloud/worker/wrangler.toml из корня проекта. **Не меняйте секрет подписи обновлений.** [Google ID token verification](https://developers.google.com/identity/gsi/web/guides/verify-google-id-token)
6. Проверьте в QA-клиенте с его адресом при сборке регистрацию через Google, повторный вход, отклонение другого Google-аккаунта, совместную цель и вклад, личный Drive, NEXORA AI, удаление только тестового профиля и сохранение ревизий второго профиля. Для проверки AI используйте простой вопрос с однозначным источником и проверьте [общую квоту](https://nexora-ai.nexora-shikami.workers.dev/quota).
7. После подготовки рабочего обновления повторите пункты 1–3 в рабочем проекте. Включайте NEXORA_GOOGLE_REQUIRED в рабочем проекте после проверки совместимости и перехода пользователей на новый клиент. Старые клиенты без Google ID-токена при включённом обязательном входе получат ошибку авторизации, локальная база сохранится.

### Разовая очистка базы бета-версии

Приватный файл ResetNexoraBetaDatabase.gs подготовлен в каталоге NEXORA-Admin-Private на компьютере владельца. Откройте именно связанную рабочую Google Таблицу и выполните функцию resetNexoraBetaDatabase из редактора Apps Script. Она проверяет точный ID таблицы, создаёт приватную копию и новую пустую папку фотографий, очищает записи всех известных листов данных, оставляя заголовки и версии схемы. Старое хранилище изображений сохраняется как приватная резервная копия. После выполнения в журнале должны быть ok: true и нулевые счётчики. Сохраните результат проверки.

Для приватной Admin Console подробное подключение к API Executable и управление профилями описано в её локальном README. Исходники и конфигурация администратора хранятся на компьютере владельца.

## 7. RC5 · восстановление через Google

Обновите Code.gs в связанном Apps Script, выполните initialize и создайте новую версию существующего развёртывания. Health-ответ должен включать google_recovery=true и owner_routing=true. На переходном этапе до стабильного клиента NEXORA_GOOGLE_REQUIRED=0 сохраняет совместимость со старыми непривязанными профилями. Привязанные профили и NEXORA AI уже требуют проверенный Google ID-токен. После проверки стабильного клиента установите NEXORA_GOOGLE_REQUIRED=1. Восстановление без файла работает для профиля, ранее связанного с Google, и при отсутствии копии на Drive создаёт новый ключ, поэтому прежний ключ перестаёт работать. Для непривязанного профиля нужен его действующий ключ или копия восстановления.

## 8. RC9 · отдельная тестовая среда

Рабочий Apps Script уже возвращает признаки инициализированного хранилища, прав AI и Google-восстановления. Отдельный ранее предоставленный QA `/exec` по-прежнему возвращает старый health-ответ без этих признаков. Для безопасных испытаний OAuth, совместных целей, фотографий и реального облачного ИИ требуется обновить именно QA-развёртывание по шагам раздела 6. Не переиспользуйте текущий рабочий профиль для destructive-тестов.

Публичная сборка больше не предлагает редактировать адрес облака. Для отдельного QA-клиента задайте `NEXORA_CLOUD_ENDPOINT` при сборке. Если специализированный тест требует изменения адреса во время запуска, соберите только локальный QA-клиент с `NEXORA_ALLOW_QA_ENDPOINT_OVERRIDE=1`; параметр исключён из production workflow.
