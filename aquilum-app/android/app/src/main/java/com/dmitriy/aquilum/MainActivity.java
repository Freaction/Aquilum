package com.dmitriy.aquilum;

import android.Manifest;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Resources;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.media.MediaMetadataRetriever;
import android.media.projection.MediaProjectionConfig;
import android.media.projection.MediaProjectionManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.Log;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodInfo;
import android.view.inputmethod.InputMethodManager;
import android.view.inputmethod.InputMethodSubtype;
import android.webkit.MimeTypeMap;

import androidx.activity.EdgeToEdge;
import androidx.activity.OnBackPressedCallback;
import androidx.activity.SystemBarStyle;
import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;
import androidx.core.content.ContextCompat;
import androidx.core.content.FileProvider;
import androidx.core.content.IntentCompat;
import androidx.core.graphics.Insets;
import androidx.core.os.ConfigurationCompat;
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
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.Collections;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

public class MainActivity extends DocumentActivity {
    private static final int SAFE_AREA = WindowInsetsCompat.Type.systemBars()
            | WindowInsetsCompat.Type.displayCutout()
            | WindowInsetsCompat.Type.ime();

    private volatile long safeArea;
    private boolean notificationsAsked;
    private ImeView ime;

    private static final int MICROPHONE = 1;
    private static final String NOTE = "com.dmitriy.aquilum.NOTE";
    private static final String DICTATE = "com.dmitriy.aquilum.DICTATE";

    private static native void onLink(String link);

    private static native void onQuickNote(boolean dictate);

    private static native void onShare(String title, String text, String files);

    private static native void onSharing();

    private static native void onMicrophone(boolean granted);

    public String languages() {
        Set<String> languages = new LinkedHashSet<>(Arrays.asList(ConfigurationCompat.getLocales(Resources.getSystem().getConfiguration()).toLanguageTags().split(",")));
        InputMethodManager keyboards = getSystemService(InputMethodManager.class);
        for (InputMethodInfo keyboard : keyboards.getEnabledInputMethodList()) {
            for (InputMethodSubtype layout : keyboards.getEnabledInputMethodSubtypeList(keyboard, true)) {
                if (layout.getMode().equals("keyboard")) languages.add(Locale.forLanguageTag(layout.getLocale().replace('_', '-')).toLanguageTag());
            }
        }
        return String.join("\n", languages);
    }

    public void askMicrophone() {
        runOnUiThread(() -> {
            if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                onMicrophone(true);
            } else {
                requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, MICROPHONE);
            }
        });
    }

    public int microphoneStart() {
        return checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED ? Recording.start(null) : 0;
    }

    public void microphoneStop() {
        Recording.stop(Recording.MICROPHONE);
    }

    private final ActivityResultLauncher<Intent> playback = registerForActivityResult(new ActivityResultContracts.StartActivityForResult(), result -> {
        Intent grant = result.getData();
        if (result.getResultCode() == RESULT_OK && grant != null) {
            try {
                ContextCompat.startForegroundService(this, new Intent(this, PlaybackService.class).putExtra(PlaybackService.CODE, result.getResultCode()).putExtra(PlaybackService.GRANT, grant));
                return;
            } catch (RuntimeException refused) {
                Log.w("Aquilum", "служба звука телефона не запущена", refused);
            }
        }
        Recording.onPlayback(0);
    });

    public void playbackStart() {
        runOnUiThread(() -> {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
                Recording.onPlayback(0);
                return;
            }
            MediaProjectionManager manager = getSystemService(MediaProjectionManager.class);
            playback.launch(Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE ? manager.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay()) : manager.createScreenCaptureIntent());
        });
    }

    public void playbackStop() {
        stopService(new Intent(this, PlaybackService.class));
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
                MainActivity.super.onKeyDown(KeyEvent.KEYCODE_BACK, new KeyEvent(now, now, KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_BACK, 0));
                MainActivity.super.onKeyUp(KeyEvent.KEYCODE_BACK, new KeyEvent(now, now, KeyEvent.ACTION_UP, KeyEvent.KEYCODE_BACK, 0));
            }
        });
        for (String folder : new String[] {"picked", "shared", "pasted", "updates"}) clear(cacheFolder(folder));
        ime = new ImeView(this);
        addContentView(ime, new ViewGroup.LayoutParams(1, 1));
        deliver(getIntent());
    }

    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        if (code != KeyEvent.KEYCODE_BACK) return super.onKeyDown(code, event);
        event.startTracking();
        return true;
    }

    @Override
    public boolean onKeyUp(int code, KeyEvent event) {
        if (code != KeyEvent.KEYCODE_BACK) return super.onKeyUp(code, event);
        if (event.isTracking() && !event.isCanceled()) getOnBackPressedDispatcher().onBackPressed();
        return true;
    }

    public void imeStart(boolean multiline, int session, int base, String text, int anchor, int cursor, int start, int end) {
        runOnUiThread(() -> ime.start(multiline, session, base, text, anchor, cursor, start, end));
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

    private void deliver(Intent intent) {
        Uri link = intent.getData();
        String action = intent.getAction();
        if (Intent.ACTION_VIEW.equals(action) && link != null) {
            onLink(link.toString());
        } else if ((intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) {
            return;
        } else if (Intent.ACTION_SEND.equals(action) || Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            share(intent);
        } else if (NOTE.equals(action)) {
            ime.showOnFocus();
            onQuickNote(false);
        } else if (DICTATE.equals(action)) {
            onQuickNote(true);
        }
    }

    private void share(Intent intent) {
        String title = intent.getStringExtra(Intent.EXTRA_SUBJECT);
        CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
        onSharing();
        List<Uri> uris = Intent.ACTION_SEND.equals(intent.getAction())
                ? Collections.singletonList(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri.class))
                : IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri.class);
        new Thread(() -> {
            StringBuilder files = new StringBuilder();
            for (Uri uri : uris == null ? Collections.<Uri>emptyList() : uris) {
                try {
                    String path = uri == null ? null : cache(uri, "shared", documentName(uri.toString()));
                    if (path != null) files.append(path).append('\n');
                } catch (RuntimeException ignored) {
                }
            }
            onShare(title, text == null ? "" : text.toString(), files.toString());
        }).start();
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

    public void setImmersive(boolean on) {
        runOnUiThread(() -> {
            WindowInsetsControllerCompat controller = WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
            controller.setSystemBarsBehavior(WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            if (on) controller.hide(WindowInsetsCompat.Type.systemBars());
            else controller.show(WindowInsetsCompat.Type.systemBars());
        });
    }

    public void keepScreenOn(boolean on) {
        runOnUiThread(() -> {
            if (on) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        });
    }

    @Override
    protected void onStop() {
        super.onStop();
        SyncService.keep(this);
        quietly(VideoPlayer::pauseAll);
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
        return cache(uri, "pasted", extension == null ? "image" : "image." + extension);
    }

    private String cache(Uri uri, String folder, String name) {
        File out = new File(cacheFolder(folder), name == null ? "file" : new File(name).getName());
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
        return new File(cacheFolder("updates"), "Aquilum.apk").getAbsolutePath();
    }

    private File cacheFolder(String name) {
        File dir = new File(getCacheDir(), name);
        dir.mkdirs();
        return dir;
    }

    private static void clear(File dir) {
        File[] files = dir.listFiles();
        if (files != null) for (File file : files) file.delete();
    }

    public void installApk(String path) {
        runOnUiThread(() -> startActivity(viewFile(path)));
    }

    public void openUri(String uri) {
        try {
            startActivity(uri.startsWith("/") ? viewFile(uri) : new Intent(uri.startsWith("package:") ? android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS : Intent.ACTION_VIEW, Uri.parse(uri)));
        } catch (ActivityNotFoundException | IllegalArgumentException ignored) {
        }
    }

    public void shareFile(String path) {
        Intent file = viewFile(path);
        Intent send = new Intent(Intent.ACTION_SEND).setType(file.getType()).putExtra(Intent.EXTRA_STREAM, file.getData()).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        send.setClipData(ClipData.newRawUri(null, file.getData()));
        startActivity(Intent.createChooser(send, null));
    }

    public String apiClients() {
        PackageManager manager = getPackageManager();
        StringBuilder clients = new StringBuilder();
        for (android.content.pm.PackageInfo info : manager.getPackagesHoldingPermissions(new String[] {ExternalApiProvider.PERMISSION}, 0)) {
            clients.append(info.packageName).append('\t').append(info.applicationInfo.loadLabel(manager)).append('\n');
        }
        return clients.toString();
    }

    private Intent viewFile(String path) {
        Uri file = FileProvider.getUriForFile(this, getPackageName() + ".updates", new File(path));
        return new Intent(Intent.ACTION_VIEW).setDataAndType(file, mimeType(path)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
    }

    public String videoPoster(String path) {
        MediaMetadataRetriever retriever = new MediaMetadataRetriever();
        try {
            retriever.setDataSource(path);
            Bitmap frame = retriever.getFrameAtTime(0, MediaMetadataRetriever.OPTION_CLOSEST_SYNC);
            if (frame == null) return null;
            File out = File.createTempFile("poster", ".jpg", cacheFolder("pasted"));
            try (OutputStream dest = new FileOutputStream(out)) {
                frame.compress(Bitmap.CompressFormat.JPEG, 90, dest);
            }
            return out.getAbsolutePath();
        } catch (IOException | RuntimeException e) {
            return null;
        } finally {
            try {
                retriever.release();
            } catch (IOException ignored) {
            }
        }
    }

    public int videoOpen(String path) {
        return VideoPlayer.open(path);
    }

    public void videoToggle(int id) {
        quietly(() -> VideoPlayer.toggle(id));
    }

    public void videoSeek(int id, double fraction) {
        quietly(() -> VideoPlayer.seek(id, fraction));
    }

    public void videoMute(int id) {
        quietly(() -> VideoPlayer.mute(id));
    }

    public double[] videoStatus(int id) {
        try {
            return VideoPlayer.status(id);
        } catch (RuntimeException e) {
            return new double[6];
        }
    }

    public boolean videoFrame(int id, int width, int height, ByteBuffer into) {
        return VideoPlayer.frame(id, width, height, into);
    }

    public void videoClose(int id) {
        quietly(() -> VideoPlayer.close(id));
    }

    private static void quietly(Runnable work) {
        try {
            work.run();
        } catch (RuntimeException ignored) {
        }
    }
}
