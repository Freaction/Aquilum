package com.dmitriy.aquilum;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Binder;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;

import org.json.JSONObject;

import java.io.File;
import java.io.FileNotFoundException;
import java.util.Iterator;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;

public class ExternalApiProvider extends ContentProvider {
    static final String PERMISSION = "com.dmitriy.aquilum.permission.ACCESS_API";
    static final String AUTHORITY = "com.dmitriy.aquilum.api";
    private static final long GRANT_TTL_MS = 10 * 60 * 1000L;

    static {
        System.loadLibrary("aquilum");
    }

    private static native String call(String dataDir, String method, String arguments);

    private final Map<String, Issued> issued = new ConcurrentHashMap<>();

    private static final class Issued {
        final File file;
        final String mime;
        final String caller;
        final long expires;

        Issued(File file, String mime, String caller, long expires) {
            this.file = file;
            this.mime = mime;
            this.caller = caller;
            this.expires = expires;
        }
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Bundle call(String method, String arg, Bundle extras) {
        getContext().enforceCallingPermission(PERMISSION, "Нет разрешения на доступ к Aquilum");
        String arguments = extras == null ? arg : extras.getString("arguments", arg);
        String dataDir = new File(getContext().getFilesDir(), "aquilum").getAbsolutePath();
        String json = call(dataDir, method == null ? "" : method, arguments == null ? "" : arguments);
        if ("export_image".equals(method)) json = shareImage(json);
        Bundle reply = new Bundle();
        reply.putString("json", json);
        return reply;
    }

    private String shareImage(String json) {
        try {
            JSONObject reply = new JSONObject(json);
            if (!reply.optBoolean("ok")) return json;
            JSONObject result = reply.optJSONObject("result");
            if (result == null) return failure("Картинка не выдана");
            String path = result.optString("file", "");
            if (path.isEmpty()) return failure("Картинка не выдана");
            String caller = callingPackage();
            if (caller == null) return failure("Не удалось определить приложение, которое запросило картинку");
            File image = new File(path).getCanonicalFile();
            if (!image.isFile()) return failure("Картинка больше недоступна");
            forgetExpired();
            String token = UUID.randomUUID().toString();
            String mime = result.optString("mimeType", "application/octet-stream");
            Uri uri = new Uri.Builder()
                    .scheme("content")
                    .authority(AUTHORITY)
                    .appendPath("export")
                    .appendPath(token)
                    .appendPath(image.getName())
                    .build();
            issued.put(token, new Issued(image, mime, caller, System.currentTimeMillis() + GRANT_TTL_MS));
            getContext().grantUriPermission(caller, uri, Intent.FLAG_GRANT_READ_URI_PERMISSION);
            result.remove("file");
            result.put("uri", uri.toString());
            return reply.toString();
        } catch (Exception error) {
            return failure(error.getMessage() == null ? "Картинка не выдана" : error.getMessage());
        }
    }

    private String callingPackage() {
        PackageManager manager = getContext().getPackageManager();
        String[] packages = manager.getPackagesForUid(Binder.getCallingUid());
        if (packages == null || packages.length == 0) return null;
        if (packages.length == 1) return packages[0];
        for (String packageName : packages) {
            if (manager.checkPermission(PERMISSION, packageName) == PackageManager.PERMISSION_GRANTED) return packageName;
        }
        return packages[0];
    }

    private void forgetExpired() {
        long now = System.currentTimeMillis();
        Iterator<Map.Entry<String, Issued>> entries = issued.entrySet().iterator();
        while (entries.hasNext()) {
            Map.Entry<String, Issued> entry = entries.next();
            if (entry.getValue().expires <= now) {
                Uri uri = new Uri.Builder()
                        .scheme("content")
                        .authority(AUTHORITY)
                        .appendPath("export")
                        .appendPath(entry.getKey())
                        .appendPath(entry.getValue().file.getName())
                        .build();
                getContext().revokeUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION);
                entries.remove();
            }
        }
    }

    private Issued lookup(Uri uri) throws FileNotFoundException {
        if (uri == null || uri.getPathSegments().size() < 2 || !"export".equals(uri.getPathSegments().get(0))) {
            throw new FileNotFoundException("Картинка не найдена");
        }
        forgetExpired();
        Issued item = issued.get(uri.getPathSegments().get(1));
        if (item == null || item.expires <= System.currentTimeMillis() || !item.file.isFile()) {
            throw new FileNotFoundException("Картинка не найдена");
        }
        // 4-arg checkUriPermission видит только отдельное право на ссылку. Если у
        // вызывающего уже есть ACCESS_API, Android это право не записывает, и
        // проверка отказывает. Вариант с readPermission принимает и ACCESS_API.
        // Токен issued и пакет caller ниже по-прежнему пускают только к URI,
        // который вернул export_image этому приложению.
        int pid = Binder.getCallingPid();
        int uid = Binder.getCallingUid();
        boolean self = uid == android.os.Process.myUid();
        boolean granted = self
                || (pid > 0 && uid > 0 && getContext().checkUriPermission(uri, PERMISSION, null, pid, uid, Intent.FLAG_GRANT_READ_URI_PERMISSION) == PackageManager.PERMISSION_GRANTED)
                || getContext().checkPermission(PERMISSION, pid, uid) == PackageManager.PERMISSION_GRANTED;
        if (!granted) {
            throw new FileNotFoundException("Нет временного права чтения этой картинки");
        }
        String[] packages = getContext().getPackageManager().getPackagesForUid(Binder.getCallingUid());
        if (!self && (packages == null || !contains(packages, item.caller))) {
            throw new FileNotFoundException("Нет временного права чтения этой картинки");
        }
        return item;
    }

    private static boolean contains(String[] packages, String caller) {
        for (String packageName : packages) if (caller.equals(packageName)) return true;
        return false;
    }

    private static String failure(String error) {
        try {
            return new JSONObject().put("ok", false).put("apiVersion", 1).put("error", error).toString();
        } catch (Exception ignored) {
            return "{\"ok\":false,\"apiVersion\":1,\"error\":\"Картинка не выдана\"}";
        }
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (mode != null && mode.contains("w")) throw new FileNotFoundException("Картинка доступна только для чтения");
        Issued item = lookup(uri);
        return ParcelFileDescriptor.open(item.file, ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) {
        return null;
    }

    @Override
    public String getType(Uri uri) {
        try {
            return lookup(uri).mime;
        } catch (FileNotFoundException missing) {
            return null;
        }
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
