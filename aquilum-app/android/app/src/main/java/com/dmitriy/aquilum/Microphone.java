package com.dmitriy.aquilum;

import android.Manifest;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import androidx.annotation.RequiresPermission;

final class Microphone {
    private static final int[] RATES = {16000, 48000, 44100};
    private static Thread worker;

    private static native void onSound(short[] samples, int count);

    @RequiresPermission(Manifest.permission.RECORD_AUDIO)
    static synchronized int start() {
        stop();
        for (int rate : RATES) {
            int size = AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT);
            if (size <= 0) continue;
            AudioRecord record;
            try {
                record = new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, Math.max(size, rate / 5 * 2));
            } catch (RuntimeException refused) {
                continue;
            }
            if (record.getState() != AudioRecord.STATE_INITIALIZED) {
                record.release();
                continue;
            }
            record.startRecording();
            worker = new Thread(() -> listen(record, rate / 50), "microphone");
            worker.start();
            return rate;
        }
        return 0;
    }

    static synchronized void stop() {
        Thread thread = worker;
        worker = null;
        if (thread == null) return;
        thread.interrupt();
        try {
            thread.join();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    private static void listen(AudioRecord record, int chunk) {
        short[] buffer = new short[chunk];
        try {
            while (!Thread.currentThread().isInterrupted()) {
                int count = record.read(buffer, 0, chunk);
                onSound(buffer, count);
                if (count < 0) return;
            }
        } finally {
            record.stop();
            record.release();
        }
    }
}
