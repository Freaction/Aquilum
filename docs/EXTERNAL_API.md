# External API для Android

Aquilum на Android отдаёт базу знаний внешним приложениям (в том числе ИИ-клиентам) через тот же набор операций, что и MCP на десктопе.

## Обнаружение без package name

В манифесте клиента:

```xml
<uses-permission android:name="com.dmitriy.aquilum.permission.ACCESS_API" />

<queries>
    <intent>
        <action android:name="com.dmitriy.aquilum.action.EXTERNAL_API" />
    </intent>
    <provider android:authorities="com.dmitriy.aquilum.api" />
</queries>
```

Поиск службы:

```java
Intent intent = new Intent("com.dmitriy.aquilum.action.EXTERNAL_API");
List<ResolveInfo> found = packageManager.queryIntentServices(intent, 0);
```

У найденного сервиса / провайдера meta-data `com.dmitriy.aquilum.api_version` = `1`.

## Доступ

1. В Aquilum: **Настройки → MCP** — включите сервер и задайте токен.
2. Тот же токен передаётся во внешний API.
3. Запись заметок подчиняется флагу «разрешить изменение» в MCP (`allow_write`).

## Вызов через ContentProvider

```java
Bundle extras = new Bundle();
extras.putString("token", "ваш-токен");
extras.putString("arguments", "{\"query\":\"проект\"}");

Bundle reply = getContentResolver().call(
    Uri.parse("content://com.dmitriy.aquilum.api/v1"),
    "search_notes",
    null,
    extras
);

boolean ok = reply.getBoolean("ok");
String json = reply.getString("json"); // полный ответ ядра
```

Ответ ядра:

```json
{ "ok": true, "apiVersion": 1, "result": { ... } }
```

или

```json
{ "ok": false, "apiVersion": 1, "error": "..." }
```

## Методы

| method | Назначение |
| --- | --- |
| `api_info` | Версия API, action, authority |
| `list_tools` | Список MCP-инструментов и схем аргументов |
| `sync_status` | Состояние облачной синхронизации |
| `sync_now` | Запустить синхронизацию (по умолчанию дождаться окончания) |
| `search_notes`, `find_notes`, `read_note`, `create_note`, `update_note`, … | Те же имена и аргументы, что у MCP |

Аргументы — JSON-объект как у MCP. Для работы с неактивной базой передавайте `workspace` (address из `list_workspaces`).

Перед важной работой с облачной базой и после серии правок имеет смысл вызвать `sync_now`.

## Служба

`com.dmitriy.aquilum.ExternalApiService` объявлена с тем же action для discovery. Основной канал вызовов — ContentProvider `call`.
