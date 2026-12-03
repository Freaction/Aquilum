# External API для Android

Aquilum на Android отдаёт базу знаний приложениям на том же телефоне через тот же набор операций, что и MCP на десктопе.

Отдельный токен не нужен. Доступ открыт, только если выполнены оба условия:

1. В Aquilum включён переключатель «Доступ для приложений» в разделе MCP настроек. По умолчанию он выключен. Запрет изменения заметок там же действует и на приложения.
2. Пользователь выдал клиенту разрешение `com.dmitriy.aquilum.permission.ACCESS_API`. Оно опасного уровня (`dangerous`), поэтому клиент запрашивает его через `requestPermissions`, и Android показывает пользователю диалог.

Приложения, получившие доступ, видны в том же разделе настроек; кнопка «Отозвать» открывает системную страницу приложения, где разрешение снимается.

Токен MCP остаётся только для HTTP/stdio на десктопе.

## Подключение

В манифесте клиента:

```xml
<uses-permission android:name="com.dmitriy.aquilum.permission.ACCESS_API" />

<queries>
    <provider android:authorities="com.dmitriy.aquilum.api" />
</queries>
```

Есть ли Aquilum с API на устройстве:

```java
ProviderInfo provider = getPackageManager().resolveContentProvider("com.dmitriy.aquilum.api", PackageManager.GET_META_DATA);
int version = provider == null ? 0 : provider.metaData.getInt("com.dmitriy.aquilum.api_version");
```

## Вызов

```java
Bundle extras = new Bundle();
extras.putString("arguments", "{\"query\":\"проект\"}");

Bundle reply = getContentResolver().call(
    Uri.parse("content://com.dmitriy.aquilum.api"),
    "search_notes",
    null,
    extras
);

JSONObject answer = new JSONObject(reply.getString("json"));
```

Ответ:

```json
{ "ok": true, "apiVersion": 1, "result": { ... } }
```

или

```json
{ "ok": false, "apiVersion": 1, "error": "..." }
```

Без разрешения `call` бросает `SecurityException`.

## Методы

| method | Назначение |
| --- | --- |
| `api_info` | authority и package; работает и при выключенном доступе |
| `list_tools` | Список MCP-инструментов и схем аргументов; работает и при выключенном доступе |
| `sync_status` | Состояние облачной синхронизации |
| `sync_now` | Запустить синхронизацию и дождаться окончания прохода, не дольше 120 с; `wait=false` — не ждать. Массовые удаления подтверждает только пользователь в Aquilum |
| `search_notes`, `find_notes`, `read_note`, `create_note`, `update_note`, … | Те же имена и аргументы, что у MCP |

Аргументы — JSON-объект как у MCP. Для работы с неактивной базой передавайте `workspace` (address из `list_workspaces`).

Ответ не больше 512 КБ: более крупный не поместится в вызов Android, вместо него придёт ошибка с просьбой сузить запрос.

Если Aquilum не открыт, для вызовов поднимается фоновое ядро; оно закрывается через 2 минуты без вызовов.
