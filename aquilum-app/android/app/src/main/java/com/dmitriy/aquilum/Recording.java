package com.dmitriy.aquilum;

import android.Manifest;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioPlaybackCaptureConfiguration;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.media.projection.MediaProjection;
import android.os.Build;
import androidx.annotation.RequiresPermission;

final class Recording {
    static final int MICROPHONE = 0;
    static final int PLAYBACK = 1;
    private static final int[] RATES = {16000, 48000, 44100};
    private static final Thread[] workers = new Thread[2];

    private static native void onSound(int lane, short[] samples, int count);

    static native void onPlayback(int rate);

    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    static synchronized int start(MediaProjection projection) {
        int lane = projection == null ? MICROPHONE : PLAYBACK;
        stop(lane);
        for (int rate : RATES) {
            int size = AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
            if (size <= 0) continue;
            AudioRecord record;
            try {
                record = open(projection, rate, Math.max(size, rate / 5 * 2));
            } catch (RuntimeException refused) {
                continue;
            }
            if (record.getState() != AudioRecord.STATE_INITIALIZED) {
                record.release();
                continue;
            }
            record.startRecording();
            workers[lane] = new Thread(() -> listen(lane, record, rate / 50), lane == MICROPHONE ? "microphone" : "playback");
            workers[lane].start();
            return rate;
        }
        return 0;
    }

    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    private static AudioRecord open(MediaProjection projection, int rate, int size) {
        if (projection == null) {
            return new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, size);
        }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) throw new UnsupportedOperationException();
        AudioPlaybackCaptureConfiguration played = new AudioPlaybackCaptureConfiguration.Builder(projection)
                .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
                .addMatchingUsage(AudioAttributes.USAGE_GAME)
                .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
                .build();
        AudioFormat format = new AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT).setSampleRate(rate).setChannelMask(AudioFormat.CHANNEL_IN_MONO).build();
        return new AudioRecord.Builder().setAudioPlaybackCaptureConfig(played).setAudioFormat(format).setBufferSizeInBytes(size).build();
    }

    static synchronized void stop(int lane) {
        Thread thread = workers[lane];
        workers[lane] = null;
        if (thread == null) return;
        thread.interrupt();
        try {
            thread.join();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    private static void listen(int lane, AudioRecord record, int chunk) {
        short[] buffer = new short[chunk];
        try {
            while (!Thread.currentThread().isInterrupted()) {
                int count = record.read(buffer, 0, chunk);
                onSound(lane, buffer, count);
                if (count < 0) return;
            }
        } finally {
            record.stop();
            record.release();
        }
    }
}
