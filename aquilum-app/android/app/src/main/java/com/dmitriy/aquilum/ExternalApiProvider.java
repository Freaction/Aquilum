package com.dmitriy.aquilum;

import android.content.ContentProvider;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.pm.ProviderInfo;
import android.content.res.AssetFileDescriptor;
import android.database.Cursor;
import android.net.Uri;
import android.os.Binder;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;

import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

public class ExternalApiProvider extends ContentProvider {
    static final String PERMISSION = "com.dmitriy.aquilum.permission.ACCESS_API";
    private static final long COPY_LIMIT = 128L * 1024 * 1024;

    static {
        System.loadLibrary("aquilum");
    }

    private native String call(String dataDir, String method, String arguments);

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

    int openContent(String link) throws IOException {
        Context context = getContext();
        Uri uri = Uri.parse(link).normalizeScheme();
        String authority = uri.getAuthority();
        if (!ContentResolver.SCHEME_CONTENT.equals(uri.getScheme()) || authority == null || authority.isEmpty()) {
            throw new IOException("некорректная ссылка content://");
        }
        long identity = Binder.clearCallingIdentity();
        try {
            String bare = authority.substring(authority.lastIndexOf('@') + 1);
            ProviderInfo owner = context.getPackageManager().resolveContentProvider(bare, 0);
            if (bare.equals(context.getPackageName()) || bare.startsWith(context.getPackageName() + ".")
                    || (owner != null && context.getPackageName().equals(owner.packageName))) {
                throw new IOException("ссылки на файлы самого Aquilum не принимаются");
            }
            AssetFileDescriptor asset = context.getContentResolver().openAssetFileDescriptor(uri, "r");
            if (asset == null) throw new FileNotFoundException("приложение-владелец не отдало файл");
            if (asset.getStartOffset() == 0 && asset.getDeclaredLength() < 0) return asset.getParcelFileDescriptor().detachFd();
            return copy(context, asset);
        } catch (SecurityException denied) {
            throw new IOException("нет права чтения: выдайте его Aquilum через grantUriPermission(\"" + context.getPackageName() + "\", uri, FLAG_GRANT_READ_URI_PERMISSION)");
        } catch (IOException | RuntimeException failed) {
            throw new IOException(failed.getMessage() == null ? failed.toString() : failed.getMessage());
        } finally {
            Binder.restoreCallingIdentity(identity);
        }
    }

    private static int copy(Context context, AssetFileDescriptor asset) throws IOException {
        File temp = null;
        try (InputStream in = asset.createInputStream()) {
            temp = File.createTempFile("api", null, context.getCacheDir());
            try (OutputStream out = new FileOutputStream(temp)) {
                byte[] buffer = new byte[64 * 1024];
                long total = 0;
                int count;
                while (total <= COPY_LIMIT && (count = in.read(buffer)) >= 0) {
                    out.write(buffer, 0, count);
                    total += count;
                }
            }
            return ParcelFileDescriptor.open(temp, ParcelFileDescriptor.MODE_READ_ONLY).detachFd();
        } finally {
            asset.close();
            if (temp != null) temp.delete();
        }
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
