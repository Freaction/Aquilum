package com.dmitriy.aquilum;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/**
 * Приёмник «Поделиться». Меню отправки запускает его в задаче присылающего приложения и со своими флагами
 * (на Samsung — MULTIPLE_TASK и NEW_DOCUMENT), отчего у MainActivity появлялся второй экземпляр, а два GameActivity
 * в одном процессе роняют приложение. Он без окна передаёт присланное единственному MainActivity и закрывается.
 */
public class RelayActivity extends Activity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        startActivity(new Intent(getIntent()).setClass(this, MainActivity.class)
                .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_GRANT_READ_URI_PERMISSION));
        finish();
    }
}
