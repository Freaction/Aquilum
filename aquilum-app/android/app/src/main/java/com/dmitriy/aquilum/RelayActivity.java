package com.dmitriy.aquilum;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

public class RelayActivity extends Activity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        startActivity(new Intent(getIntent()).setClass(this, MainActivity.class)
                .setFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_GRANT_READ_URI_PERMISSION));
        finish();
    }
}
