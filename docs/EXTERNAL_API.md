# External API для Android

Aquilum на Android отдаёт базу знаний внешним приложениям (в том числе ИИ-клиентам) через тот же набор операций, что и MCP на десктопе.

Отдельный токен не нужен. Доступ открыт, только если выполнены оба условия:

1. В Aquilum включён переключатель «Доступ для приложений» в разделе MCP настроек. По умолчанию он выключен. Запрет изменения заметок там же действует и на внешние приложения.
2. Пользователь выдал клиенту разрешение `com.dmitriy.aquilum.permission.ACCESS_API`. Оно опасного уровня (`dangerous`), поэтому клиент запрашивает его во время работы через `requestPermissions`, и Android показывает пользователю диалог.

Токен MCP остаётся только для HTTP/stdio на десктопе.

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

## Вызов через ContentProvider

```java
Bundle extras = new Bundle();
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
| `api_info` | Версия API, action, authority; работает и при выключенном доступе |
| `list_tools` | Список MCP-инструментов и схем аргументов; работает и при выключенном доступе |
| `sync_status` | Состояние облачной синхронизации |
| `sync_now` | Запустить синхронизацию и дождаться окончания, не дольше 120 с; `wait=false` — не ждать. Массовые удаления подтверждает только пользователь в Aquilum |
| `search_notes`, `find_notes`, `read_note`, `create_note`, `update_note`, … | Те же имена и аргументы, что у MCP |

Ответ не больше 512 КБ: более крупный ответ не поместится в вызов Android, вместо него придёт ошибка с просьбой сузить запрос.

Если Aquilum не открыт, для вызовов поднимается фоновое ядро; оно закрывается через 2 минуты без вызовов.

Аргументы — JSON-объект как у MCP. Для работы с неактивной базой передавайте `workspace` (address из `list_workspaces`).

Перед важной работой с облачной базой и после серии правок имеет смысл вызвать `sync_now`.

## Служба

`com.dmitriy.aquilum.ExternalApiService` нужна только для поиска Aquilum по action, к ней не подключаются. Все вызовы идут через ContentProvider `call`.
