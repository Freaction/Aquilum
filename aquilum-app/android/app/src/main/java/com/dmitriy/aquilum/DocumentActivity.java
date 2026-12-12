package com.dmitriy.aquilum;

import android.Manifest;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.webkit.MimeTypeMap;

import androidx.activity.result.ActivityResultLauncher;
import androidx.activity.result.contract.ActivityResultContracts;

import com.google.androidgamesdk.GameActivity;

import java.io.FileNotFoundException;
import java.util.LinkedHashSet;

public abstract class DocumentActivity extends GameActivity {
    private final ActivityResultLauncher<Intent> documents = registerForActivityResult(
            new ActivityResultContracts.StartActivityForResult(),
            result -> onDocument(result.getResultCode() == RESULT_OK && result.getData() != null ? result.getData().getDataString() : null));

    private final ActivityResultLauncher<Uri> folders = registerForActivityResult(
            new ActivityResultContracts.OpenDocumentTree(),
            tree -> onDocument(tree == null ? null : tree.toString()));
    private final ActivityResultLauncher<Intent> access = registerForActivityResult(
            new ActivityResultContracts.StartActivityForResult(),
            result -> chooseFolder());
    private final ActivityResultLauncher<String[]> legacyAccess = registerForActivityResult(
            new ActivityResultContracts.RequestMultiplePermissions(),
            granted -> chooseFolder());

    private static native void onDocument(String uri);

    /** A vault is a plain folder the app reads by path, so the picker needs access to all files first. */
    public void pickFolder() {
        runOnUiThread(() -> {
            if (canReadFiles()) {
                chooseFolder();
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                askAllFiles();
            } else {
                legacyAccess.launch(new String[] {Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE});
            }
        });
    }

    public String storageRoot() {
        return Environment.getExternalStorageDirectory().getPath();
    }

    public boolean canReadFiles() {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                ? Environment.isExternalStorageManager()
                : checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED;
    }

    private void askAllFiles() {
        try {
            access.launch(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.fromParts("package", getPackageName(), null)));
        } catch (ActivityNotFoundException e) {
            access.launch(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
        }
    }

    private void chooseFolder() {
        if (!canReadFiles()) {
            onDocument(null);
            return;
        }
        try {
            folders.launch(null);
        } catch (ActivityNotFoundException e) {
            onDocument(null);
        }
    }

    public void pickDocument(String extensions) {
        LinkedHashSet<String> types = new LinkedHashSet<>();
        for (String extension : extensions.split(" ")) types.add(mimeType(extension));
        ask(new Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*").putExtra(Intent.EXTRA_MIME_TYPES, types.toArray(new String[0])));
    }

    public void createDocument(String name) {
        String extension = name.substring(name.lastIndexOf('.') + 1);
        ask(new Intent(Intent.ACTION_CREATE_DOCUMENT).setType(mimeType(extension)).putExtra(Intent.EXTRA_TITLE, name));
    }

    public String documentName(String uri) {
        try (Cursor cursor = getContentResolver().query(Uri.parse(uri), new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            return cursor != null && cursor.moveToFirst() ? cursor.getString(0) : null;
        }
    }

    public int openDocument(String uri, String mode) throws FileNotFoundException {
        return getContentResolver().openFileDescriptor(Uri.parse(uri), mode).detachFd();
    }

    public String cacheDir() {
        return getCacheDir().getPath();
    }

    private void ask(Intent intent) {
        runOnUiThread(() -> {
            try {
                documents.launch(intent.addCategory(Intent.CATEGORY_OPENABLE));
            } catch (ActivityNotFoundException e) {
                onDocument(null);
            }
        });
    }

    private static String mimeType(String extension) {
        String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension);
        return type == null ? "application/octet-stream" : type;
    }
}
