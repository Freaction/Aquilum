package com.dmitriy.aquilum;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;

import java.io.File;

public class ExternalApiProvider extends ContentProvider {
    static final String PERMISSION = "com.dmitriy.aquilum.permission.ACCESS_API";

    static {
        System.loadLibrary("aquilum");
    }

    private static native String call(String dataDir, String method, String arguments);

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        getContext().enforceCallingPermission(PERMISSION, "Нет разрешения на доступ к Aquilum");
        String arguments = extras == null ? arg : extras.getString("arguments", arg);
        String dataDir = new File(getContext().getFilesDir(), "aquilum").getAbsolutePath();
        Bundle reply = new Bundle();
        reply.putString("json", call(dataDir, method == null ? "" : method, arguments == null ? "" : arguments));
        return reply;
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
