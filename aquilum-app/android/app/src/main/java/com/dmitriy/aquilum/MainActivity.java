package com.dmitriy.aquilum;

import android.Manifest;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.MimeTypeMap;

import androidx.activity.EdgeToEdge;
import androidx.activity.OnBackPressedCallback;
import androidx.activity.SystemBarStyle;
import androidx.core.content.FileProvider;
import androidx.core.graphics.Insets;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import androidx.lifecycle.Lifecycle;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

public class MainActivity extends DocumentActivity {
    private static final int SAFE_AREA = WindowInsetsCompat.Type.systemBars()
            | WindowInsetsCompat.Type.displayCutout()
            | WindowInsetsCompat.Type.ime();

    private volatile long safeArea;
    private boolean notificationsAsked;
    private ImeView ime;

    private static final int MICROPHONE = 1;

    private static native void onLink(String link);

    private static native void onMicrophone(boolean granted);

    public void askMicrophone() {
        runOnUiThread(() -> {
            if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                onMicrophone(true);
            } else {
                requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MICROPHONE);
            }
        });
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == MICROPHONE) {
            onMicrophone(grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED);
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        EdgeToEdge.enable(this);
        super.onCreate(savedInstanceState);
        getOnBackPressedDispatcher().addCallback(this, new OnBackPressedCallback(true) {
            @Override
            public void handleOnBackPressed() {
                View decor = getWindow().getDecorView();
                WindowInsetsCompat insets = ViewCompat.getRootWindowInsets(decor);
                if (insets != null && insets.isVisible(WindowInsetsCompat.Type.ime())) {
                    WindowCompat.getInsetsController(getWindow(), decor).hide(WindowInsetsCompat.Type.ime());
                    return;
                }
                long now = SystemClock.uptimeMillis();
                onKeyDown(KeyEvent.KEYCODE_BACK, new KeyEvent(now, now, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_BACK, 0));
                onKeyUp(KeyEvent.KEYCODE_BACK, new KeyEvent(now, now, KeyEvent.ACTION_UP, KeyEvent.KEYCODE_BACK, 0));
            }
        });
        deliver(getIntent());
        new File(updateFile()).delete();
        ime = new ImeView(this);
        addContentView(ime, new ViewGroup.LayoutParams(1, 1));
    }

    public void imeStart(boolean multiline, int session) {
        runOnUiThread(() -> ime.start(multiline, session));
    }

    public void imeStop() {
        runOnUiThread(ime::stop);
    }

    public void imeShow() {
        runOnUiThread(ime::show);
    }

    public void imeApply(int applied, int base, String text, int anchor, int cursor, int start, int end) {
        runOnUiThread(() -> ime.apply(applied, base, text, anchor, cursor, start, end));
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        deliver(intent);
    }

    private static void deliver(Intent intent) {
        Uri link = intent.getData();
        if (Intent.ACTION_VIEW.equals(intent.getAction()) && link != null) {
            onLink(link.toString());
        }
    }

    public void leave() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    public void setDarkTheme(boolean dark) {
        runOnUiThread(() -> {
            SystemBarStyle style = dark
                    ? SystemBarStyle.dark(Color.TRANSPARENT)
                    : SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT);
            EdgeToEdge.enable(this, style, style);
            WindowInsetsControllerCompat controller = WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
            controller.setAppearanceLightStatusBars(!dark);
            controller.setAppearanceLightNavigationBars(!dark);
        });
    }

    @Override
    protected void onStop() {
        super.onStop();
        SyncService.keep(this);
    }

    public void syncProgress(String title, int done, int total) {
        runOnUiThread(() -> {
            boolean visible = getLifecycle().getCurrentState().isAtLeast(Lifecycle.State.STARTED);
            SyncService.progress(this, visible, title, done, total);
            if (visible && total > 0) {
                askNotifications();
            }
        });
    }

    public void syncFinished() {
        runOnUiThread(SyncService::finished);
    }

    private void askNotifications() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && !notificationsAsked
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            notificationsAsked = true;
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 0);
        }
    }

    @Override
    public WindowInsetsCompat onApplyWindowInsets(View view, WindowInsetsCompat insets) {
        Insets safe = insets.getInsets(SAFE_AREA);
        safeArea = (long) safe.left | (long) safe.top << 16 | (long) safe.right << 32 | (long) safe.bottom << 48;
        return super.onApplyWindowInsets(view, insets);
    }

    public long safeArea() {
        return safeArea;
    }

    public void copyText(String text) {
        ClipboardManager clipboard = getSystemService(ClipboardManager.class);
        clipboard.setPrimaryClip(ClipData.newPlainText("Aquilum", text));
    }

    private ClipData.Item pasted() {
        ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
        return clip == null || clip.getItemCount() == 0 ? null : clip.getItemAt(0);
    }

    public String pasteText() {
        ClipData.Item item = pasted();
        CharSequence text = item == null ? null : item.coerceToText(this);
        return text == null ? null : text.toString();
    }

    public String pasteHtml() {
        ClipData.Item item = pasted();
        return item == null ? null : item.getHtmlText();
    }

    public String pasteImage() {
        ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
        if (clip == null) return null;
        for (int i = 0; i < clip.getItemCount(); i++) {
            Uri uri = clip.getItemAt(i).getUri();
            String path = uri == null ? null : cacheImage(uri, getContentResolver().getType(uri));
            if (path != null) return path;
        }
        return null;
    }

    String cacheImage(Uri uri, String mime) {
        if (mime != null && !mime.startsWith("image/")) return null;
        String extension = mime == null ? null : MimeTypeMap.getSingleton().getExtensionFromMimeType(mime);
        File dir = new File(getCacheDir(), "pasted");
        dir.mkdirs();
        File out = new File(dir, extension == null ? "image" : "image." + extension);
        try (InputStream in = getContentResolver().openInputStream(uri); OutputStream dest = new FileOutputStream(out)) {
            if (in == null) return null;
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) > 0) dest.write(buf, 0, n);
            return out.getAbsolutePath();
        } catch (IOException ignored) {
            return null;
        }
    }

    public String updateFile() {
        File dir = new File(getCacheDir(), "updates");
        dir.mkdirs();
        return new File(dir, "Aquilum.apk").getAbsolutePath();
    }

    public void installApk(String path) {
        Uri apk = FileProvider.getUriForFile(this, getPackageName() + ".updates", new File(path));
        Intent intent = new Intent(Intent.ACTION_VIEW)
                .setDataAndType(apk, "application/vnd.android.package-archive")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        runOnUiThread(() -> startActivity(intent));
    }

    public void openUri(String uri) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(uri)));
        } catch (ActivityNotFoundException ignored) {
        }
    }
}
