package com.dmitriy.aquilum;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;

import org.json.JSONObject;

public class ExternalApiProvider extends ContentProvider {
    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        getContext().enforceCallingPermission("com.dmitriy.aquilum.permission.ACCESS_API", "Нет разрешения на доступ к Aquilum");
        if (method == null || method.isEmpty()) {
            return failure("Не указан метод");
        }
        String arguments = extras == null ? "{}" : extras.getString("arguments", "{}");
        if ((arguments == null || arguments.isEmpty() || "{}".equals(arguments)) && arg != null && !arg.isEmpty()) {
            arguments = arg;
        }
        String json = ExternalApi.call(getContext(), method, arguments);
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
