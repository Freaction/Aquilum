package com.dmitriy.aquilum;

import android.media.MediaPlayer;
import android.os.Build;
import android.util.SparseArray;
import android.view.Surface;

import java.io.IOException;
import java.nio.ByteBuffer;

final class VideoPlayer {
    private static final int LONGEST = 1280;
    private static final SparseArray<VideoPlayer> OPEN = new SparseArray<>();
    private static int last;

    private final MediaPlayer player;
    private final VideoFrames frames;
    private final int width;
    private final int height;
    private final double duration;
    private volatile boolean playing;
    private boolean muted;

    private VideoPlayer(MediaPlayer player, VideoFrames frames, int width, int height) {
        this.player = player;
        this.frames = frames;
        this.width = width;
        this.height = height;
        duration = player.getDuration() / 1000.0;
        player.setOnCompletionListener(done -> playing = false);
    }

    static synchronized int open(String path) {
        MediaPlayer player = new MediaPlayer();
        VideoFrames frames = null;
        try {
            player.setDataSource(path);
            player.prepare();
            if (player.getVideoWidth() <= 0 || player.getVideoHeight() <= 0) throw new IOException(path);
            float scale = Math.min(1f, (float) LONGEST / Math.max(player.getVideoWidth(), player.getVideoHeight()));
            int width = Math.max(1, Math.round(player.getVideoWidth() * scale));
            int height = Math.max(1, Math.round(player.getVideoHeight() * scale));
            frames = new VideoFrames(width, height);
            Surface surface = frames.start();
            if (surface == null) throw new IOException(path);
            player.setSurface(surface);
            OPEN.put(++last, new VideoPlayer(player, frames, width, height));
            return last;
        } catch (IOException | InterruptedException | RuntimeException e) {
            player.release();
            if (frames != null) frames.release();
            return -1;
        }
    }

    private static synchronized VideoPlayer get(int id) {
        return OPEN.get(id);
    }

    static void toggle(int id) {
        VideoPlayer video = get(id);
        if (video == null) return;
        if (video.playing) video.player.pause();
        else video.player.start();
        video.playing = !video.playing;
    }

    static void seek(int id, double fraction) {
        VideoPlayer video = get(id);
        if (video == null) return;
        long at = (long) (fraction * video.duration * 1000);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) video.player.seekTo(at, MediaPlayer.SEEK_CLOSEST);
        else video.player.seekTo((int) at);
    }

    static void mute(int id) {
        VideoPlayer video = get(id);
        if (video == null) return;
        video.muted = !video.muted;
        float volume = video.muted ? 0f : 1f;
        video.player.setVolume(volume, volume);
    }

    static double[] status(int id) {
        VideoPlayer video = get(id);
        if (video == null) return new double[6];
        return new double[] {video.playing ? 1 : 0, video.player.getCurrentPosition() / 1000.0, video.duration,
                video.muted ? 1 : 0, video.width, video.height};
    }

    static boolean frame(int id, int width, int height, ByteBuffer into) {
        VideoPlayer video = get(id);
        return video != null && video.frames.copy(width, height, into);
    }

    static synchronized void close(int id) {
        VideoPlayer video = OPEN.get(id);
        if (video == null) return;
        OPEN.remove(id);
        video.player.release();
        video.frames.release();
    }

    static synchronized void pauseAll() {
        for (int i = 0; i < OPEN.size(); i++) {
            VideoPlayer video = OPEN.valueAt(i);
            if (video.playing) video.player.pause();
            video.playing = false;
        }
    }
}
