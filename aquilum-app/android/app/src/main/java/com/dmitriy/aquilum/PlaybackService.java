package com.dmitriy.aquilum;

import android.Manifest;
import android.app.Notification;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.os.IBinder;
import android.util.Log;

import androidx.core.app.NotificationChannelCompat;
import androidx.core.app.NotificationCompat;
import androidx.core.app.NotificationManagerCompat;
import androidx.core.app.ServiceCompat;
import androidx.core.content.IntentCompat;

public class PlaybackService extends Service {
    static final String CODE = "code";
    static final String GRANT = "grant";
    private static final int NOTIFICATION = 2;
    private static final String CHANNEL = "playback";

    private MediaProjection projection;

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        int rate = 0;
        try {
            NotificationManagerCompat.from(this).createNotificationChannel(new NotificationChannelCompat.Builder(CHANNEL, NotificationManagerCompat.IMPORTANCE_LOW).setName(getString(R.string.playback_channel)).build());
            ServiceCompat.startForeground(this, NOTIFICATION, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION);
            Intent grant = IntentCompat.getParcelableExtra(intent, GRANT, Intent.class);
            projection = getSystemService(MediaProjectionManager.class).getMediaProjection(intent.getIntExtra(CODE, 0), grant);
            if (projection != null && checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                rate = Recording.start(projection);
            }
        } catch (RuntimeException refused) {
            Log.w("Aquilum", "звук телефона не записывается", refused);
        }
        Recording.onPlayback(rate);
        if (rate == 0) stopSelf();
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        Recording.stop(Recording.PLAYBACK);
        if (projection != null) projection.stop();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private Notification notification() {
        Intent open = new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return new NotificationCompat.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_btn_speak_now)
                .setContentTitle(getString(R.string.playback_title))
                .setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE))
                .setOngoing(true)
                .build();
    }
}
