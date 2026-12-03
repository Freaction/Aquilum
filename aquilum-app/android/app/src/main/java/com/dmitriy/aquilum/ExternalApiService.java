package com.dmitriy.aquilum;

import android.app.Service;
import android.content.Intent;
import android.os.IBinder;

public class ExternalApiService extends Service {
    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
