package com.dmitriy.aquilum;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;

import org.json.JSONObject;

/**
 * Публичная точка входа для внешних приложений.
 *
 * <p>Обнаружение: intent-filter с action {@link ExternalApi#ACTION}
 * и meta-data {@link ExternalApi#META_API_VERSION}.
 *
 * <p>Вызов:
 * <pre>
 * Bundle extras = new Bundle();
 * extras.putString("token", mcpToken);
 * extras.putString("arguments", "{\"query\":\" Aquilum \"}");
 * Bundle result = context.getContentResolver().call(
 *     Uri.parse("content://com.dmitriy.aquilum.api/v1"),
 *     "search_notes",
 *     null,
 *     extras);
 * </pre>
 *
 * <p>Ответ: Bundle с полями {@code ok} (boolean), {@code json} (строка ответа ядра),
 * при ошибке также {@code error}.
 */
public class ExternalApiProvider extends ContentProvider {
    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        if (method == null || method.isEmpty()) {
            return failure("Не указан метод");
        }
        String token = extras == null ? null : extras.getString("token");
        if (token == null && arg != null && !arg.isEmpty()) {
            token = arg;
        }
        String arguments = extras == null ? "{}" : extras.getString("arguments", "{}");
        String json = ExternalApi.call(getContext(), token, method, arguments);
        Bundle result = new Bundle();
        result.putString("json", json);
        try {
            JSONObject parsed = new JSONObject(json);
            boolean ok = parsed.optBoolean("ok", false);
            result.putBoolean("ok", ok);
            if (!ok) {
                result.putString("error", parsed.optString("error", json));
            } else if (parsed.has("result")) {
                result.putString("result", parsed.get("result").toString());
            }
        } catch (Exception parseError) {
            result.putBoolean("ok", false);
            result.putString("error", json);
        }
        return result;
    }

    private static Bundle failure(String message) {
        Bundle result = new Bundle();
        result.putBoolean("ok", false);
        result.putString("error", message);
        result.putString("json", "{\"ok\":false,\"error\":\"" + message.replace("\"", "\\\"") + "\"}");
        return result;
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) {
        return null;
    }

    @Override
    public String getType(Uri uri) {
        return null;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        return 0;
    }
}
