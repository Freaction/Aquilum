package com.dmitriy.aquilum;

import android.content.Context;

import java.io.File;

/**
 * JNI-мост к локальному API базы знаний Aquilum.
 * Внешние приложения ходят через {@link ExternalApiProvider}, не вызывая этот класс напрямую.
 * Доступ на Android ограничивается permission {@code ACCESS_API}, отдельный токен не нужен.
 */
final class ExternalApi {
    static final String ACTION = "com.dmitriy.aquilum.action.EXTERNAL_API";
    static final String AUTHORITY = "com.dmitriy.aquilum.api";
    static final String META_API_VERSION = "com.dmitriy.aquilum.api_version";
    static final int API_VERSION = 1;

    static {
        System.loadLibrary("aquilum");
    }

    private ExternalApi() {}

    static native String nativeCall(String dataDir, String method, String arguments);

    static String dataDir(Context context) {
        return new File(context.getFilesDir(), "aquilum").getAbsolutePath();
    }

    static String call(Context context, String method, String arguments) {
        return nativeCall(dataDir(context), method, arguments == null ? "{}" : arguments);
    }
}
