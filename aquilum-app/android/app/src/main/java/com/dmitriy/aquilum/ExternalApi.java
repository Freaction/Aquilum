package com.dmitriy.aquilum;

import android.content.Context;

import java.io.File;

final class ExternalApi {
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
