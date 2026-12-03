package com.dmitriy.aquilum;

import android.graphics.SurfaceTexture;
import android.opengl.EGL14;
import android.opengl.EGLConfig;
import android.opengl.EGLContext;
import android.opengl.EGLDisplay;
import android.opengl.EGLSurface;
import android.opengl.GLES11Ext;
import android.opengl.GLES20;
import android.os.Handler;
import android.os.HandlerThread;
import android.view.Surface;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.util.concurrent.CountDownLatch;

final class VideoFrames implements SurfaceTexture.OnFrameAvailableListener {
    private static final String VERTEX = "attribute vec2 at;\n"
            + "uniform mat4 turn;\n"
            + "varying vec2 uv;\n"
            + "void main() {\n"
            + "  uv = (turn * vec4((at + 1.0) * 0.5, 0.0, 1.0)).xy;\n"
            + "  gl_Position = vec4(at.x, -at.y, 0.0, 1.0);\n"
            + "}\n";
    private static final String FRAGMENT = "#extension GL_OES_EGL_image_external : require\n"
            + "precision mediump float;\n"
            + "varying vec2 uv;\n"
            + "uniform samplerExternalOES frame;\n"
            + "void main() {\n"
            + "  gl_FragColor = texture2D(frame, uv);\n"
            + "}\n";

    private long size;
    private long want;
    private long shown;
    private boolean latched;
    private final HandlerThread thread = new HandlerThread("video");
    private final Handler handler;
    private ByteBuffer front;
    private ByteBuffer back;
    private final FloatBuffer quad = ByteBuffer.allocateDirect(32).order(ByteOrder.nativeOrder()).asFloatBuffer();
    private final float[] turn = new float[16];
    private final int[] names = new int[3];
    private final Object lock = new Object();
    private boolean fresh;
    private EGLDisplay display = EGL14.EGL_NO_DISPLAY;
    private EGLContext context = EGL14.EGL_NO_CONTEXT;
    private EGLSurface surface = EGL14.EGL_NO_SURFACE;
    private int program;
    private int turnAt;
    private SurfaceTexture input;
    private Surface output;

    VideoFrames(int width, int height) {
        want = pack(width, height);
        thread.start();
        handler = new Handler(thread.getLooper());
    }

    Surface start() throws InterruptedException {
        CountDownLatch ready = new CountDownLatch(1);
        handler.post(() -> {
            try {
                setUp();
            } catch (RuntimeException e) {
                output = null;
            } finally {
                ready.countDown();
            }
        });
        ready.await();
        return output;
    }

    private void setUp() {
        display = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY);
        int[] version = new int[2];
        if (!EGL14.eglInitialize(display, version, 0, version, 1)) throw new IllegalStateException("EGL");
        int[] wanted = {EGL14.EGL_RENDERABLE_TYPE, EGL14.EGL_OPENGL_ES2_BIT, EGL14.EGL_SURFACE_TYPE, EGL14.EGL_PBUFFER_BIT,
                EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_ALPHA_SIZE, 8, EGL14.EGL_NONE};
        EGLConfig[] configs = new EGLConfig[1];
        int[] found = new int[1];
        if (!EGL14.eglChooseConfig(display, wanted, 0, configs, 0, 1, found, 0) || found[0] == 0) throw new IllegalStateException("EGL");
        context = EGL14.eglCreateContext(display, configs[0], EGL14.EGL_NO_CONTEXT, new int[] {EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE}, 0);
        surface = EGL14.eglCreatePbufferSurface(display, configs[0], new int[] {EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE}, 0);
        if (!EGL14.eglMakeCurrent(display, surface, surface, context)) throw new IllegalStateException("EGL");
        GLES20.glGenTextures(2, names, 0);
        GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, names[0]);
        GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR);
        GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR);
        GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_WRAP_S, GLES20.GL_CLAMP_TO_EDGE);
        GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_WRAP_T, GLES20.GL_CLAMP_TO_EDGE);
        GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, names[1]);
        GLES20.glGenFramebuffers(1, names, 2);
        GLES20.glBindFramebuffer(GLES20.GL_FRAMEBUFFER, names[2]);
        GLES20.glFramebufferTexture2D(GLES20.GL_FRAMEBUFFER, GLES20.GL_COLOR_ATTACHMENT0, GLES20.GL_TEXTURE_2D, names[1], 0);
        program = link();
        GLES20.glUseProgram(program);
        turnAt = GLES20.glGetUniformLocation(program, "turn");
        quad.put(new float[] {-1, -1, 1, -1, -1, 1, 1, 1}).position(0);
        int at = GLES20.glGetAttribLocation(program, "at");
        GLES20.glEnableVertexAttribArray(at);
        GLES20.glVertexAttribPointer(at, 2, GLES20.GL_FLOAT, false, 0, quad);
        GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, names[0]);
        input = new SurfaceTexture(names[0]);
        input.setDefaultBufferSize((int) (want >> 32), (int) want);
        input.setOnFrameAvailableListener(this, handler);
        output = new Surface(input);
    }

    private static int shader(int kind, String source) {
        int shader = GLES20.glCreateShader(kind);
        GLES20.glShaderSource(shader, source);
        GLES20.glCompileShader(shader);
        int[] done = new int[1];
        GLES20.glGetShaderiv(shader, GLES20.GL_COMPILE_STATUS, done, 0);
        if (done[0] == 0) throw new IllegalStateException(GLES20.glGetShaderInfoLog(shader));
        return shader;
    }

    private static int link() {
        int program = GLES20.glCreateProgram();
        GLES20.glAttachShader(program, shader(GLES20.GL_VERTEX_SHADER, VERTEX));
        GLES20.glAttachShader(program, shader(GLES20.GL_FRAGMENT_SHADER, FRAGMENT));
        GLES20.glLinkProgram(program);
        int[] done = new int[1];
        GLES20.glGetProgramiv(program, GLES20.GL_LINK_STATUS, done, 0);
        if (done[0] == 0) throw new IllegalStateException(GLES20.glGetProgramInfoLog(program));
        return program;
    }

    @Override
    public void onFrameAvailable(SurfaceTexture texture) {
        if (input == null) return;
        input.updateTexImage();
        latched = true;
        draw();
    }

    private static long pack(int width, int height) {
        return ((long) width << 32) | height;
    }

    private void draw() {
        long next;
        synchronized (lock) {
            next = want;
        }
        int width = (int) (next >> 32);
        int height = (int) next;
        if (next != size) {
            size = next;
            GLES20.glTexImage2D(GLES20.GL_TEXTURE_2D, 0, GLES20.GL_RGBA, width, height, 0, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, null);
            GLES20.glViewport(0, 0, width, height);
            back = ByteBuffer.allocateDirect(width * height * 4);
        }
        input.getTransformMatrix(turn);
        GLES20.glUniformMatrix4fv(turnAt, 1, false, turn, 0);
        GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4);
        back.rewind();
        GLES20.glReadPixels(0, 0, width, height, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, back);
        synchronized (lock) {
            ByteBuffer done = back;
            back = shown == next ? front : ByteBuffer.allocateDirect(done.capacity());
            front = done;
            shown = next;
            fresh = true;
        }
    }

    boolean copy(int width, int height, ByteBuffer into) {
        long asked = pack(width, height);
        synchronized (lock) {
            if (asked != want) {
                want = asked;
                handler.post(() -> {
                    if (input != null && latched) draw();
                });
            }
            if (!fresh || shown != asked || into.capacity() < front.capacity()) return false;
            front.rewind();
            into.rewind();
            into.put(front);
            fresh = false;
            return true;
        }
    }

    void release() {
        handler.post(() -> {
            if (input != null) {
                input.release();
                input = null;
            }
            if (output != null) output.release();
            if (context != EGL14.EGL_NO_CONTEXT) {
                GLES20.glDeleteFramebuffers(1, names, 2);
                GLES20.glDeleteTextures(2, names, 0);
                GLES20.glDeleteProgram(program);
                EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT);
                EGL14.eglDestroySurface(display, surface);
                EGL14.eglDestroyContext(display, context);
            }
            EGL14.eglReleaseThread();
        });
        thread.quitSafely();
    }
}
