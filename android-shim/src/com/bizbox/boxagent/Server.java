package com.bizbox.boxagent;

import android.app.UiAutomation;
import android.content.ClipData;
import android.graphics.Bitmap;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.Image;
import android.media.ImageReader;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.media.MediaRecorder;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;
import android.os.Looper;
import android.os.SystemClock;
import android.view.InputDevice;
import android.view.InputEvent;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;

import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.ByteArrayOutputStream;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.Deque;

/**
 * Thin Android shim for `app_process`.
 * Implements #1 (in-RAM getprop + persistent sh), #2 (warm ImageReader GetFrame),
 * #3 (persistent video/control daemon), and #4 (binary P5UI + event cache).
 */
public final class Server {
    private Server() {}

    private static Object sInputManager;
    private static Method sInjectMethod;
    private static Method sGetPhysicalDisplayIds;
    private static Method sGetPhysicalDisplayToken;
    private static Method sSetDisplayPowerMethod;
    private static Object sIClipboard;
    private static Method sSetPrimaryClipMethod;
    private static int sSetPrimaryClipArgCount;
    private static Method sSysPropGet;
    private static UiAutomation sUiAutomation;
    private static volatile boolean sUiDirty = true;
    private static volatile boolean sUiBinDirty = true;
    private static volatile String sCachedUiJson = "[]";
    private static volatile byte[] sCachedUiBin = new byte[]{0, 0};

    private static BufferedWriter sShellIn;
    private static BufferedReader sShellOut;
    private static final Object sShellLock = new Object();

    private static ImageReader sFrameReader;
    private static IBinder sFrameDisplay;
    private static volatile byte[] sLastFrameRgba;
    private static volatile int sLastFrameW = 0;
    private static volatile int sLastFrameH = 0;
    private static final Object sFrameLock = new Object();

    private static final int MAX_POINTERS = 10;
    private static int sActivePointers = 0;
    private static final long[] sPointerIds = new long[MAX_POINTERS];
    private static final MotionEvent.PointerProperties[] sTouchProps = new MotionEvent.PointerProperties[MAX_POINTERS];
    private static final MotionEvent.PointerCoords[] sTouchCoords = new MotionEvent.PointerCoords[MAX_POINTERS];
    private static long sTouchDownTime = 0;

    static {
        for (int i = 0; i < MAX_POINTERS; i++) {
            sTouchProps[i] = new MotionEvent.PointerProperties();
            sTouchProps[i].toolType = MotionEvent.TOOL_TYPE_FINGER;
            sTouchCoords[i] = new MotionEvent.PointerCoords();
        }
    }

    private static native int nativeStartServer(String ctrlSocket);
    private static native int nativeAcceptVideoClient(String vidSocket);
    private static native int nativeSendVideoFrame(
        int width, int height, long ptsUs, boolean isConfig, boolean isKeyframe, byte[] data
    );
    private static native int nativeAcceptAudioClient(String audSocket);
    private static native int nativeSendAudioFrame(
        int sampleRate, int channels, long ptsUs, byte[] data
    );

    public static void main(String[] args) {
        String libPath = args.length > 0 ? args[0] : "/data/local/tmp/libbox_agent.so";
        String ctrlSocket = args.length > 1 ? args[1] : "pixel5_remote_ctrl";
        String vidSocket = args.length > 2 ? args[2] : "";
        String audSocket = args.length > 3 ? args[3] : "";
        final int maxSize = args.length > 4 ? Integer.parseInt(args[4]) : 1280;

        // Android releases this lock when the owning process exits.
        if (ctrlSocket.matches("box_adb_[0-9a-f]{24}_ctrl")) {
            try (java.io.RandomAccessFile lockFile = new java.io.RandomAccessFile(
                    "/data/local/tmp/" + ctrlSocket + ".lock", "rw");
                 java.nio.channels.FileLock lock = lockFile.getChannel().tryLock()) {
                if (lock != null) {
                    run(libPath, ctrlSocket, vidSocket, audSocket, maxSize);
                }
            } catch (java.io.IOException e) {
                throw new IllegalStateException("Cannot lock agent " + ctrlSocket, e);
            }
            return;
        }
        run(libPath, ctrlSocket, vidSocket, audSocket, maxSize);
    }

    private static void run(String libPath, String ctrlSocket, String vidSocket, String audSocket, int maxSize) {
        prepareLooper();
        initCaches(!ctrlSocket.startsWith("box_adb_m_"));
        System.load(libPath);

        if (!vidSocket.isEmpty()) {
            final String vSock = vidSocket;
            Thread vidThread = new Thread(new Runnable() {
                @Override
                public void run() {
                    runVideoLoop(vSock, maxSize);
                }
            }, "box-video");
            vidThread.setDaemon(true);
            vidThread.start();
        }

        if (!audSocket.isEmpty()) {
            final String aSock = audSocket;
            Thread audThread = new Thread(new Runnable() {
                @Override
                public void run() {
                    runAudioLoop(aSock);
                }
            }, "box-audio");
            audThread.setDaemon(true);
            audThread.start();
        }

        int rc = nativeStartServer(ctrlSocket);
        if (rc != 0) {
            System.err.println("box-agent nativeStartServer failed: " + rc);
        }
        System.exit(rc);
    }

    @SuppressWarnings("deprecation")
    private static void prepareLooper() {
        if (Looper.getMainLooper() == null) {
            Looper.prepareMainLooper();
        }
    }

    private static void initCaches(boolean useUiAutomation) {
        try {
            Class<?> sp = Class.forName("android.os.SystemProperties");
            sSysPropGet = sp.getMethod("get", String.class);
        } catch (Throwable ignored) {}

        try {
            Class<?> imClass = (Build.VERSION.SDK_INT >= 34)
                ? Class.forName("android.hardware.input.InputManagerGlobal")
                : Class.forName("android.hardware.input.InputManager");
            sInputManager = imClass.getMethod("getInstance").invoke(null);
            sInjectMethod = imClass.getMethod("injectInputEvent", InputEvent.class, int.class);
        } catch (Throwable ignored) {}

        for (String className : new String[]{"com.android.server.display.DisplayControl", "android.view.SurfaceControl"}) {
            try {
                Class<?> displayControl = loadDisplayControl(className);
                Method ids = displayControl.getMethod("getPhysicalDisplayIds");
                Method token = displayControl.getMethod("getPhysicalDisplayToken", long.class);
                Class<?> surfaceControl = Class.forName("android.view.SurfaceControl");
                sSetDisplayPowerMethod = surfaceControl.getMethod("setDisplayPowerMode", IBinder.class, int.class);
                sGetPhysicalDisplayIds = ids;
                sGetPhysicalDisplayToken = token;
                break;
            } catch (Throwable ignored) {}
        }

        try {
            Class<?> sm = Class.forName("android.os.ServiceManager");
            IBinder binder = (IBinder) sm.getMethod("getService", String.class).invoke(null, "clipboard");
            Class<?> stub = Class.forName("android.content.IClipboard$Stub");
            sIClipboard = stub.getMethod("asInterface", IBinder.class).invoke(null, binder);
            for (Method m : sIClipboard.getClass().getMethods()) {
                if ("setPrimaryClip".equals(m.getName())) {
                    sSetPrimaryClipMethod = m;
                    sSetPrimaryClipArgCount = m.getParameterTypes().length;
                    break;
                }
            }
        } catch (Throwable ignored) {}

        if (useUiAutomation) {
            try {
                HandlerThread ht = new HandlerThread("box-uiautomation");
                ht.start();
                Class<?> connCls = Class.forName("android.app.UiAutomationConnection");
                Object conn = connCls.getDeclaredConstructor().newInstance();
                Class<?> iface = Class.forName("android.app.IUiAutomationConnection");
                Constructor<UiAutomation> ctor = UiAutomation.class.getDeclaredConstructor(Looper.class, iface);
                ctor.setAccessible(true);
                UiAutomation uia = ctor.newInstance(ht.getLooper(), conn);
                try {
                    Method connectFlags = UiAutomation.class.getDeclaredMethod("connect", int.class);
                    connectFlags.setAccessible(true);
                    connectFlags.invoke(uia, 1); // FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES
                } catch (NoSuchMethodException missing) {
                    Method connect = UiAutomation.class.getDeclaredMethod("connect");
                    connect.setAccessible(true);
                    connect.invoke(uia);
                }
                try {
                    android.accessibilityservice.AccessibilityServiceInfo serviceInfo = uia.getServiceInfo();
                    if (serviceInfo != null) {
                        serviceInfo.flags |= android.accessibilityservice.AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS
                                | android.accessibilityservice.AccessibilityServiceInfo.FLAG_REPORT_VIEW_IDS;
                        uia.setServiceInfo(serviceInfo);
                    }
                } catch (Throwable ignored) {}
                uia.setOnAccessibilityEventListener(new UiAutomation.OnAccessibilityEventListener() {
                    @Override
                    public void onAccessibilityEvent(AccessibilityEvent event) {
                        int t = event.getEventType();
                        if (t == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
                                || t == AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED
                                || t == AccessibilityEvent.TYPE_VIEW_SCROLLED
                                || t == AccessibilityEvent.TYPE_WINDOWS_CHANGED
                                || t == AccessibilityEvent.TYPE_VIEW_TEXT_CHANGED) {
                            sUiDirty = true;
                            sUiBinDirty = true;
                        }
                    }
                });
                sUiAutomation = uia;
            } catch (Throwable ignored) {}
        }

        // #1: Persistent /system/bin/sh worker
        try {
            Process proc = new ProcessBuilder("/system/bin/sh").redirectErrorStream(true).start();
            sShellIn = new BufferedWriter(new OutputStreamWriter(proc.getOutputStream(), StandardCharsets.UTF_8));
            sShellOut = new BufferedReader(new InputStreamReader(proc.getInputStream(), StandardCharsets.UTF_8));
        } catch (Throwable ignored) {}
    }

    private static Class<?> loadDisplayControl(String name) throws ReflectiveOperationException {
        try {
            return Class.forName(name);
        } catch (ClassNotFoundException missing) {
            if (!"com.android.server.display.DisplayControl".equals(name)) throw missing;
            // Android 14+ hosts this API and its JNI outside the app-process classpath.
            String classpath = System.getenv("SYSTEMSERVERCLASSPATH");
            if (classpath == null || classpath.isEmpty()) throw missing;
            Class<?> factory = Class.forName("com.android.internal.os.ClassLoaderFactory");
            Method create = factory.getDeclaredMethod("createClassLoader",
                    String.class, String.class, String.class, ClassLoader.class,
                    int.class, boolean.class, String.class);
            ClassLoader loader = (ClassLoader) create.invoke(null, classpath, null, null,
                    Server.class.getClassLoader(), 0, true, null);
            Class<?> control = loader.loadClass(name);
            Method load = Runtime.class.getDeclaredMethod("loadLibrary0", Class.class, String.class);
            load.setAccessible(true);
            load.invoke(Runtime.getRuntime(), control, "android_servers");
            return control;
        }
    }

    private static int sFramePhysW = 0;
    private static int sFramePhysH = 0;

    private static void ensureWarmFrameReader() {
        synchronized (sFrameLock) {
            int[] phys = queryLogicalSize();
            if (sFrameReader != null && phys[0] == sFramePhysW && phys[1] == sFramePhysH) {
                return;
            }
            if (sFrameDisplay != null) {
                try {
                    Class<?> sc = Class.forName("android.view.SurfaceControl");
                    sc.getMethod("destroyDisplay", IBinder.class).invoke(null, sFrameDisplay);
                } catch (Throwable ignored) {}
                sFrameDisplay = null;
            }
            if (sFrameReader != null) {
                try { sFrameReader.close(); } catch (Throwable ignored) {}
                sFrameReader = null;
            }
            HandlerThread ht = null;
            ImageReader reader = null;
            try {
                int[] scaled = scaleImageToMax(phys[0], phys[1], 720);
                if (scaled == null) return;
                final int fw = scaled[0];
                final int fh = scaled[1];
                ht = new HandlerThread("box-frame-reader");
                ht.start();
                Handler handler = new Handler(ht.getLooper());
                reader = ImageReader.newInstance(fw, fh, PixelFormat.RGBA_8888, 2);
                reader.setOnImageAvailableListener(new ImageReader.OnImageAvailableListener() {
                    @Override
                    public void onImageAvailable(ImageReader r) {
                        Image img = null;
                        try {
                            img = r.acquireLatestImage();
                            if (img == null) return;
                            Image.Plane plane = img.getPlanes()[0];
                            ByteBuffer buf = plane.getBuffer();
                            int rowStride = plane.getRowStride();
                            int pixelStride = plane.getPixelStride();
                            byte[] rgba = new byte[fw * fh * 4];
                            if (rowStride == fw * 4 && pixelStride == 4) {
                                buf.get(rgba);
                            } else {
                                byte[] row = new byte[rowStride];
                                for (int y = 0; y < fh; y++) {
                                    buf.position(y * rowStride);
                                    buf.get(row, 0, Math.min(rowStride, buf.remaining()));
                                    System.arraycopy(row, 0, rgba, y * fw * 4, fw * 4);
                                }
                            }
                            sLastFrameW = fw;
                            sLastFrameH = fh;
                            sLastFrameRgba = rgba;
                        } catch (Throwable ignored) {
                        } finally {
                            if (img != null) img.close();
                        }
                    }
                }, handler);
                IBinder display = createVirtualDisplaySurface("box-fast-frame", phys[0], phys[1], fw, fh, reader.getSurface());
                sFrameDisplay = display;
                sFrameReader = reader;
                sFramePhysW = phys[0];
                sFramePhysH = phys[1];
            } catch (Throwable ignored) {
                if (reader != null) {
                    try { reader.close(); } catch (Throwable ignored2) {}
                }
                if (ht != null) {
                    try { ht.quitSafely(); } catch (Throwable ignored2) {}
                }
            }
        }
    }

    /** #1: Fast shell execution (in-RAM simple getprop + persistent sh pipe). */
    public static String execShell(String cmd) {
        if (cmd == null) return "";
        String trimmed = cmd.trim();
        if (trimmed.startsWith("getprop ") && sSysPropGet != null) {
            String key = trimmed.substring(8).trim();
            if (key.matches("[A-Za-z0-9_.-]+")) {
                try {
                    Object val = sSysPropGet.invoke(null, key);
                    return (val != null ? val.toString() : "") + "\n";
                } catch (Throwable ignored) {}
            }
        }
        synchronized (sShellLock) {
            if (sShellIn == null || sShellOut == null) return "";
            try {
                final String sentinel = "__BOX_SH_DONE_" + Long.toHexString(System.nanoTime()) + "__";
                sShellIn.write(trimmed);
                sShellIn.newLine();
                sShellIn.write("echo " + sentinel);
                sShellIn.newLine();
                sShellIn.flush();
                StringBuilder out = new StringBuilder();
                String line;
                while ((line = sShellOut.readLine()) != null) {
                    if (sentinel.equals(line)) break;
                    out.append(line).append('\n');
                }
                return out.toString();
            } catch (Throwable t) {
                return "";
            }
        }
    }

    private static int[] queryLogicalSize() {
        try {
            Class<?> dmg = Class.forName("android.hardware.display.DisplayManagerGlobal");
            Object inst = dmg.getMethod("getInstance").invoke(null);
            Object info = dmg.getMethod("getDisplayInfo", int.class).invoke(inst, 0);
            if (info != null) {
                Field fw = info.getClass().getField("logicalWidth");
                Field fh = info.getClass().getField("logicalHeight");
                int w = fw.getInt(info);
                int h = fh.getInt(info);
                if (w > 0 && h > 0) return new int[]{w, h};
            }
        } catch (Throwable ignored) {}
        return new int[]{1080, 2340};
    }

    private static int[] scaleImageToMax(int w, int h, int maxSize) {
        if (w <= 0 || h <= 0 || maxSize < 0) {
            return null;
        }
        if (maxSize == 0 || (w <= maxSize && h <= maxSize)) {
            return new int[]{w, h};
        }
        int sw, sh;
        if (w >= h) {
            sw = maxSize;
            sh = (int) (((long) h * (long) maxSize) / (long) w);
        } else {
            sh = maxSize;
            sw = (int) (((long) w * (long) maxSize) / (long) h);
        }
        return new int[]{Math.max(1, sw), Math.max(1, sh)};
    }

    private static int[] scaleToMax(int w, int h, int maxSize) {
        if (w < 16 || h < 16 || maxSize < 0 || (maxSize > 0 && maxSize < 16)) {
            return null;
        }
        if (maxSize == 0 || (w <= maxSize && h <= maxSize)) {
            return new int[]{w & ~1, h & ~1};
        }
        int sw, sh;
        if (w >= h) {
            sw = maxSize;
            sh = (int) (((long) h * (long) maxSize) / (long) w);
        } else {
            sh = maxSize;
            sw = (int) (((long) w * (long) maxSize) / (long) h);
        }
        int aw = sw & ~7;
        int ah = sh & ~7;
        if (aw < 16 || ah < 16) {
            return null;
        }
        return new int[]{aw, ah};
    }

    /** #3: Persistent video daemon loop — stays alive across client disconnects. */
    private static void runVideoLoop(String vidSocket, int maxSize) {
        while (true) {
            if (nativeAcceptVideoClient(vidSocket) != 0) {
                return;
            }
            boolean clientAlive = true;
            int consecutiveErrors = 0;
            while (clientAlive) {
                int[] phys = queryLogicalSize();
                int[] enc = scaleToMax(phys[0], phys[1], maxSize);
                if (enc == null) {
                    clientAlive = false;
                    break;
                }
                int width = enc[0];
                int height = enc[1];

                MediaCodec codec = null;
                IBinder display = null;
                Surface surface = null;
                try {
                    MediaFormat fmt = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, width, height);
                    fmt.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface);
                    fmt.setInteger(MediaFormat.KEY_BIT_RATE, 4_000_000);
                    fmt.setInteger(MediaFormat.KEY_FRAME_RATE, 30);
                    fmt.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2);
                    fmt.setInteger(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 100_000);
                    try {
                        if (Build.VERSION.SDK_INT >= 30) {
                            fmt.setInteger(MediaFormat.KEY_LATENCY, 0);
                        }
                        fmt.setInteger(MediaFormat.KEY_PRIORITY, 0);
                        fmt.setInteger("max-bframes", 0);
                        fmt.setInteger(MediaFormat.KEY_OPERATING_RATE, 60);
                    } catch (Throwable ignored) {}

                    codec = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC);
                    codec.configure(fmt, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
                    surface = codec.createInputSurface();
                    codec.start();

                    display = createVirtualDisplaySurface("box-mirror", phys[0], phys[1], width, height, surface);

                    MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
                    int frameCounter = 0;
                    while (clientAlive) {
                        if ((++frameCounter % 15) == 0) {
                            int[] now = queryLogicalSize();
                            if (now[0] != phys[0] || now[1] != phys[1]) {
                                break;
                            }
                        }
                        int idx = codec.dequeueOutputBuffer(info, 40_000);
                        if (idx >= 0) {
                            ByteBuffer buf = codec.getOutputBuffer(idx);
                            if (buf != null && info.size > 0) {
                                byte[] bytes = new byte[info.size];
                                buf.position(info.offset);
                                buf.get(bytes);
                                boolean isConfig = (info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) != 0;
                                boolean isKey = (info.flags & MediaCodec.BUFFER_FLAG_KEY_FRAME) != 0;
                                int rc = nativeSendVideoFrame(width, height, info.presentationTimeUs, isConfig, isKey, bytes);
                                if (rc != 0) {
                                    clientAlive = false;
                                    codec.releaseOutputBuffer(idx, false);
                                    break;
                                }
                                consecutiveErrors = 0;
                            }
                            codec.releaseOutputBuffer(idx, false);
                        }
                    }
                } catch (Throwable t) {
                    if (++consecutiveErrors >= 5) {
                        clientAlive = false;
                    } else {
                        try { Thread.sleep(150); } catch (InterruptedException ignored) {}
                    }
                } finally {
                    if (codec != null) {
                        try { codec.stop(); } catch (Throwable ignored) {}
                        try { codec.release(); } catch (Throwable ignored) {}
                    }
                    if (surface != null) {
                        try { surface.release(); } catch (Throwable ignored) {}
                    }
                    if (display != null) {
                        try {
                            Class<?> sc = Class.forName("android.view.SurfaceControl");
                            sc.getMethod("destroyDisplay", IBinder.class).invoke(null, display);
                        } catch (Throwable ignored) {}
                    }
                }
            }
        }
    }

    private static void runAudioLoop(String audSocket) {
        while (true) {
            if (nativeAcceptAudioClient(audSocket) != 0) {
                return;
            }
            final int rate = 48_000;
            final int minBuf = AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_STEREO, AudioFormat.ENCODING_PCM_16BIT);
            if (minBuf <= 0) return;
            AudioRecord rec = null;
            try {
                rec = new AudioRecord(
                    MediaRecorder.AudioSource.MIC, rate,
                    AudioFormat.CHANNEL_IN_STEREO, AudioFormat.ENCODING_PCM_16BIT,
                    Math.max(minBuf, 4096)
                );
                rec.startRecording();
                byte[] buf = new byte[2048];
                while (true) {
                    int n = rec.read(buf, 0, buf.length);
                    if (n <= 0) {
                        break;
                    }
                    byte[] slice = new byte[n];
                    System.arraycopy(buf, 0, slice, 0, n);
                    if (nativeSendAudioFrame(rate, 2, SystemClock.elapsedRealtimeNanos() / 1000L, slice) != 0) {
                        break;
                    }
                }
            } catch (Throwable ignored) {
            } finally {
                if (rec != null) {
                    try { rec.stop(); } catch (Throwable ignored) {}
                    try { rec.release(); } catch (Throwable ignored) {}
                }
            }
        }
    }

    private static IBinder createVirtualDisplaySurface(
        String name, int physW, int physH, int w, int h, Surface surface
    ) throws Exception {
        Class<?> sc = Class.forName("android.view.SurfaceControl");
        Method createDisplay = sc.getMethod("createDisplay", String.class, boolean.class);
        IBinder display = (IBinder) createDisplay.invoke(null, name, false);

        Method openTx = sc.getMethod("openTransaction");
        Method setSurface = sc.getMethod("setDisplaySurface", IBinder.class, Surface.class);
        Method setProjection = sc.getMethod("setDisplayProjection", IBinder.class, int.class, Rect.class, Rect.class);
        Method setLayerStack = sc.getMethod("setDisplayLayerStack", IBinder.class, int.class);
        Method closeTx = sc.getMethod("closeTransaction");

        openTx.invoke(null);
        try {
            setSurface.invoke(null, display, surface);
            setProjection.invoke(null, display, 0, new Rect(0, 0, physW, physH), new Rect(0, 0, w, h));
            setLayerStack.invoke(null, display, 0);
        } finally {
            closeTx.invoke(null);
        }
        return display;
    }

    public static boolean setDisplayPower(int mode) {
        try {
            if (sGetPhysicalDisplayIds == null || sGetPhysicalDisplayToken == null
                    || sSetDisplayPowerMethod == null) {
                System.err.println("box-agent: physical display power API unavailable");
                return false;
            }
            long[] ids = (long[]) sGetPhysicalDisplayIds.invoke(null);
            if (ids == null || ids.length == 0) return false;
            boolean anyOk = false;
            for (long id : ids) {
                IBinder token = (IBinder) sGetPhysicalDisplayToken.invoke(null, id);
                if (token != null) {
                    sSetDisplayPowerMethod.invoke(null, token, mode);
                    anyOk = true;
                }
            }
            return anyOk;
        } catch (Throwable t) {
            System.err.println("box-agent: display power failed: " + t);
            if (t.getCause() != null) {
                System.err.println("box-agent: display power cause: " + t.getCause());
            }
            return false;
        }
    }

    public static boolean setClipboard(String text, boolean paste) {
        try {
            if (sIClipboard == null || sSetPrimaryClipMethod == null) {
                return false;
            }
            ClipData clip = ClipData.newPlainText("boxremote", text);
            Object[] args = new Object[sSetPrimaryClipArgCount];
            args[0] = clip;
            if (sSetPrimaryClipArgCount > 1) args[1] = "com.android.shell";
            Class<?>[] pts = sSetPrimaryClipMethod.getParameterTypes();
            for (int i = 2; i < sSetPrimaryClipArgCount; i++) {
                if (pts[i] == int.class) args[i] = 0;
            }
            sSetPrimaryClipMethod.invoke(sIClipboard, args);
            return !paste || injectKey(KeyEvent.KEYCODE_PASTE);
        } catch (Throwable t) {
            return false;
        }
    }

    public static String getClipboard() {
        try {
            if (sIClipboard == null) return null;
            Method m = null;
            for (Method cand : sIClipboard.getClass().getMethods()) {
                if ("getPrimaryClip".equals(cand.getName())) {
                    m = cand;
                    break;
                }
            }
            if (m == null) return null;
            Class<?>[] pts = m.getParameterTypes();
            Object[] args = new Object[pts.length];
            if (pts.length >= 1 && pts[0] == String.class) args[0] = "com.android.shell";
            for (int i = 1; i < pts.length; i++) {
                if (pts[i] == int.class) args[i] = 0;
            }
            Object clipObj = m.invoke(sIClipboard, args);
            if (!(clipObj instanceof ClipData)) return "";
            ClipData clip = (ClipData) clipObj;
            if (clip.getItemCount() <= 0) return "";
            CharSequence cs = clip.getItemAt(0).getText();
            return cs != null ? cs.toString() : "";
        } catch (Throwable t) {
            return null;
        }
    }

    public static boolean injectTouch(int action, long pointerId, int x, int y) {
        try {
            long now = SystemClock.uptimeMillis();
            synchronized (sTouchProps) {
                int idx = -1;
                for (int i = 0; i < sActivePointers; i++) {
                    if (sPointerIds[i] == pointerId) {
                        idx = i;
                        break;
                    }
                }

                int meAction;
                if (action == 0) {
                    if (idx < 0) {
                        if (sActivePointers >= MAX_POINTERS) return false;
                        idx = sActivePointers++;
                        sPointerIds[idx] = pointerId;
                    }
                    sTouchProps[idx].id = (int) (pointerId & 31);
                    sTouchProps[idx].toolType = MotionEvent.TOOL_TYPE_FINGER;
                    sTouchCoords[idx].x = x;
                    sTouchCoords[idx].y = y;
                    sTouchCoords[idx].pressure = 1f;
                    sTouchCoords[idx].size = 1f;
                    if (sActivePointers == 1) {
                        sTouchDownTime = now;
                        meAction = MotionEvent.ACTION_DOWN;
                    } else {
                        meAction = MotionEvent.ACTION_POINTER_DOWN | (idx << MotionEvent.ACTION_POINTER_INDEX_SHIFT);
                    }
                    MotionEvent event = MotionEvent.obtain(
                        sTouchDownTime, now, meAction, sActivePointers, sTouchProps, sTouchCoords,
                        0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0
                    );
                    boolean ok = injectInputEvent(event);
                    event.recycle();
                    return ok;
                } else if (action == 2) {
                    if (idx < 0) return false;
                    sTouchCoords[idx].x = x;
                    sTouchCoords[idx].y = y;
                    MotionEvent event = MotionEvent.obtain(
                        sTouchDownTime, now, MotionEvent.ACTION_MOVE, sActivePointers, sTouchProps, sTouchCoords,
                        0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0
                    );
                    boolean ok = injectInputEvent(event);
                    event.recycle();
                    return ok;
                } else {
                    if (idx < 0) return false;
                    sTouchCoords[idx].x = x;
                    sTouchCoords[idx].y = y;
                    sTouchCoords[idx].pressure = 0f;
                    meAction = (sActivePointers == 1)
                        ? MotionEvent.ACTION_UP
                        : (MotionEvent.ACTION_POINTER_UP | (idx << MotionEvent.ACTION_POINTER_INDEX_SHIFT));
                    MotionEvent event = MotionEvent.obtain(
                        sTouchDownTime, now, meAction, sActivePointers, sTouchProps, sTouchCoords,
                        0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0
                    );
                    boolean ok = injectInputEvent(event);
                    event.recycle();
                    for (int i = idx; i < sActivePointers - 1; i++) {
                        sPointerIds[i] = sPointerIds[i + 1];
                        sTouchProps[i].id = sTouchProps[i + 1].id;
                        sTouchCoords[i].x = sTouchCoords[i + 1].x;
                        sTouchCoords[i].y = sTouchCoords[i + 1].y;
                        sTouchCoords[i].pressure = sTouchCoords[i + 1].pressure;
                        sTouchCoords[i].size = sTouchCoords[i + 1].size;
                    }
                    sActivePointers--;
                    return ok;
                }
            }
        } catch (Throwable t) {
            return false;
        }
    }

    public static boolean injectMouse(int action, int buttons, int x, int y) {
        try {
            long now = SystemClock.uptimeMillis();
            int meAction;
            switch (action) {
                case 0: meAction = MotionEvent.ACTION_HOVER_MOVE; break;
                case 1: meAction = MotionEvent.ACTION_DOWN; break;
                case 2: meAction = MotionEvent.ACTION_UP; break;
                default: meAction = MotionEvent.ACTION_MOVE; break;
            }
            MotionEvent.PointerProperties[] props = new MotionEvent.PointerProperties[1];
            props[0] = new MotionEvent.PointerProperties();
            props[0].id = 0;
            props[0].toolType = MotionEvent.TOOL_TYPE_MOUSE;
            MotionEvent.PointerCoords[] coords = new MotionEvent.PointerCoords[1];
            coords[0] = new MotionEvent.PointerCoords();
            coords[0].x = x;
            coords[0].y = y;
            coords[0].pressure = (action == 2 || action == 0) ? 0f : 1f;
            MotionEvent event = MotionEvent.obtain(
                now, now, meAction, 1, props, coords,
                0, buttons, 1f, 1f, 0, 0, InputDevice.SOURCE_MOUSE, 0
            );
            boolean ok = injectInputEvent(event);
            event.recycle();
            return ok;
        } catch (Throwable t) {
            return false;
        }
    }

    /** #2: Warm ImageReader GetFrame (uses 720p cache when maxSize <= 720, native takeScreenshot when maxSize == 0 or > 720). */
    public static byte[] getFrame(int maxSize, int format, int quality) {
        if (maxSize < 0) return new byte[0];
        boolean wantWarmScaled = maxSize > 0 && maxSize <= 720;
        if (wantWarmScaled) {
            ensureWarmFrameReader();
            try {
                byte[] rgba = sLastFrameRgba;
                int w = sLastFrameW;
                int h = sLastFrameH;
                if (rgba != null && w > 0 && h > 0 && maxSize <= Math.max(w, h)) {
                    if (format == 2 && w <= maxSize && h <= maxSize) {
                        byte[] out = new byte[4 + rgba.length];
                        out[0] = (byte) ((w >> 8) & 0xFF);
                        out[1] = (byte) (w & 0xFF);
                        out[2] = (byte) ((h >> 8) & 0xFF);
                        out[3] = (byte) (h & 0xFF);
                        System.arraycopy(rgba, 0, out, 4, rgba.length);
                        return out;
                    }
                    Bitmap bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
                    bmp.copyPixelsFromBuffer(ByteBuffer.wrap(rgba));
                    int[] scaled = scaleImageToMax(w, h, maxSize);
                    if (scaled == null) {
                        bmp.recycle();
                        return new byte[0];
                    }
                    if (scaled[0] != w || scaled[1] != h) {
                        Bitmap resized = Bitmap.createScaledBitmap(bmp, scaled[0], scaled[1], false);
                        if (resized != bmp) bmp.recycle();
                        bmp = resized;
                        w = scaled[0];
                        h = scaled[1];
                    }
                    if (format == 2) {
                        byte[] out = new byte[4 + w * h * 4];
                        out[0] = (byte) ((w >> 8) & 0xFF);
                        out[1] = (byte) (w & 0xFF);
                        out[2] = (byte) ((h >> 8) & 0xFF);
                        out[3] = (byte) (h & 0xFF);
                        bmp.copyPixelsToBuffer(ByteBuffer.wrap(out, 4, w * h * 4));
                        bmp.recycle();
                        return out;
                    }
                    ByteArrayOutputStream baos = new ByteArrayOutputStream(32 * 1024);
                    baos.write((w >> 8) & 0xFF);
                    baos.write(w & 0xFF);
                    baos.write((h >> 8) & 0xFF);
                    baos.write(h & 0xFF);
                    bmp.compress(format == 1 ? Bitmap.CompressFormat.PNG : Bitmap.CompressFormat.JPEG,
                            Math.max(10, Math.min(100, quality)), baos);
                    bmp.recycle();
                    return baos.toByteArray();
                }
            } catch (Throwable ignored) {}
        }

        // Fallback to UiAutomation.takeScreenshot() on very first frame
        if (sUiAutomation == null) return new byte[0];
        try {
            Bitmap bmp = sUiAutomation.takeScreenshot();
            if (bmp == null) return new byte[0];
            int w = bmp.getWidth();
            int h = bmp.getHeight();
            int[] scaled = scaleImageToMax(w, h, maxSize);
            if (scaled == null) {
                bmp.recycle();
                return new byte[0];
            }
            if (scaled[0] != w || scaled[1] != h) {
                Bitmap resized = Bitmap.createScaledBitmap(bmp, scaled[0], scaled[1], false);
                if (resized != bmp) bmp.recycle();
                bmp = resized;
                w = scaled[0];
                h = scaled[1];
            }
            if (format == 2) {
                byte[] out = new byte[4 + w * h * 4];
                out[0] = (byte) ((w >> 8) & 0xFF);
                out[1] = (byte) (w & 0xFF);
                out[2] = (byte) ((h >> 8) & 0xFF);
                out[3] = (byte) (h & 0xFF);
                bmp.copyPixelsToBuffer(ByteBuffer.wrap(out, 4, w * h * 4));
                bmp.recycle();
                return out;
            }
            ByteArrayOutputStream baos = new ByteArrayOutputStream(32 * 1024);
            baos.write((w >> 8) & 0xFF);
            baos.write(w & 0xFF);
            baos.write((h >> 8) & 0xFF);
            baos.write(h & 0xFF);
            bmp.compress(format == 1 ? Bitmap.CompressFormat.PNG : Bitmap.CompressFormat.JPEG,
                    Math.max(10, Math.min(100, quality)), baos);
            bmp.recycle();
            return baos.toByteArray();
        } catch (Throwable t) {
            return new byte[0];
        }
    }

    private static final MotionEvent.PointerProperties[] sScrollProps = { new MotionEvent.PointerProperties() };
    private static final MotionEvent.PointerCoords[] sScrollCoords = { new MotionEvent.PointerCoords() };

    public static boolean injectScroll(int x, int y, int hscroll, int vscroll) {
        try {
            long now = SystemClock.uptimeMillis();
            synchronized (sScrollProps) {
                sScrollProps[0].clear();
                sScrollProps[0].id = 0;
                sScrollProps[0].toolType = MotionEvent.TOOL_TYPE_MOUSE;
                sScrollCoords[0].clear();
                sScrollCoords[0].x = x;
                sScrollCoords[0].y = y;
                sScrollCoords[0].setAxisValue(MotionEvent.AXIS_HSCROLL, hscroll);
                sScrollCoords[0].setAxisValue(MotionEvent.AXIS_VSCROLL, vscroll);
                MotionEvent event = MotionEvent.obtain(
                    now, now, MotionEvent.ACTION_SCROLL, 1, sScrollProps, sScrollCoords,
                    0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_MOUSE, 0
                );
                boolean ok = injectInputEvent(event);
                event.recycle();
                return ok;
            }
        } catch (Throwable t) {
            return false;
        }
    }

    public static boolean injectKey(int keycode) {
        return injectKeyMeta(keycode, 0);
    }

    public static boolean injectKeyMeta(int keycode, int metastate) {
        try {
            long now = SystemClock.uptimeMillis();
            KeyEvent down = new KeyEvent(now, now, KeyEvent.ACTION_DOWN, keycode, 0, metastate, KeyCharacterMap.VIRTUAL_KEYBOARD, 0);
            KeyEvent up = new KeyEvent(now, now, KeyEvent.ACTION_UP, keycode, 0, metastate, KeyCharacterMap.VIRTUAL_KEYBOARD, 0);
            return injectInputEvent(down) && injectInputEvent(up);
        } catch (Throwable t) {
            return false;
        }
    }

    private static boolean injectInputEvent(InputEvent event) throws Exception {
        if (sInputManager == null || sInjectMethod == null) return false;
        return Boolean.TRUE.equals(sInjectMethod.invoke(sInputManager, event, 0));
    }

    private static volatile int sLastUiWindowId = -1;
    private static volatile String sLastUiPackage = "";

    private static AccessibilityNodeInfo resolveActiveRoot() {
        if (sUiAutomation == null) return null;
        AccessibilityNodeInfo root = null;
        try {
            java.util.List<AccessibilityWindowInfo> wins = sUiAutomation.getWindows();
            if (wins != null) {
                for (AccessibilityWindowInfo win : wins) {
                    if (win != null && win.isActive() && win.isFocused()
                            && win.getType() == AccessibilityWindowInfo.TYPE_APPLICATION) {
                        root = win.getRoot();
                        if (root != null) break;
                    }
                }
            }
        } catch (Throwable ignored) {}
        if (root == null) {
            root = sUiAutomation.getRootInActiveWindow();
        }
        if (root != null) {
            int wid = root.getWindowId();
            CharSequence p = root.getPackageName();
            String pkg = p != null ? p.toString() : "";
            if (wid != sLastUiWindowId || !pkg.equals(sLastUiPackage)) {
                sLastUiWindowId = wid;
                sLastUiPackage = pkg;
                sUiBinDirty = true;
                sUiDirty = true;
            }
        }
        return root;
    }

    /** #4: Binary P5UI tree export with event + active-window cache. */
    public static byte[] getUiTreeBin() {
        try {
            return getUiTreeBin(resolveActiveRoot(), false);
        } catch (Throwable error) {
            return new byte[]{0, 0};
        }
    }

    public static byte[] getUiSnapshot(boolean refresh) {
        try {
            AccessibilityNodeInfo root = resolveActiveRoot();
            if (root == null) return null;
            CharSequence name = root.getPackageName();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            writeStrBe(out, name == null ? "" : name.toString());
            byte[] nodes = getUiTreeBin(root, refresh);
            out.write(nodes, 0, nodes.length);
            return out.toByteArray();
        } catch (Throwable error) {
            return null;
        }
    }

    private static byte[] getUiTreeBin(AccessibilityNodeInfo root, boolean refresh) {
        try {
            if (root == null) return new byte[]{0, 0};
            if (!refresh && !sUiBinDirty && sCachedUiBin != null) {
                return sCachedUiBin;
            }

            ByteArrayOutputStream baos = new ByteArrayOutputStream(4096);
            baos.write(0);
            baos.write(0);
            Deque<AccessibilityNodeInfo> stack = new ArrayDeque<>();
            stack.push(root);
            Rect rect = new Rect();
            int count = 0;

            while (!stack.isEmpty() && count < 400) {
                AccessibilityNodeInfo node = stack.pop();
                if (!node.isVisibleToUser()) {
                    continue;
                }
                CharSequence txt = node.getText();
                CharSequence desc = node.getContentDescription();
                String id = node.getViewIdResourceName();
                boolean clickable = node.isClickable();

                if (clickable || (txt != null && txt.length() > 0) || (desc != null && desc.length() > 0)) {
                    node.getBoundsInScreen(rect);
                    baos.write(clickable ? 1 : 0);
                    writeIntBe(baos, rect.left);
                    writeIntBe(baos, rect.top);
                    writeIntBe(baos, rect.right);
                    writeIntBe(baos, rect.bottom);
                    writeStrBe(baos, id != null ? id : "");
                    writeStrBe(baos, txt != null ? txt.toString() : "");
                    writeStrBe(baos, desc != null ? desc.toString() : "");
                    count++;
                }

                for (int i = node.getChildCount() - 1; i >= 0; i--) {
                    AccessibilityNodeInfo child = node.getChild(i);
                    if (child != null) stack.push(child);
                }
            }
            byte[] out = baos.toByteArray();
            out[0] = (byte) ((count >> 8) & 0xFF);
            out[1] = (byte) (count & 0xFF);
            sCachedUiBin = out;
            sUiBinDirty = false;
            return out;
        } catch (Throwable t) {
            return new byte[]{0, 0};
        }
    }

    private static void writeIntBe(ByteArrayOutputStream baos, int v) {
        baos.write((v >> 24) & 0xFF);
        baos.write((v >> 16) & 0xFF);
        baos.write((v >> 8) & 0xFF);
        baos.write(v & 0xFF);
    }

    private static void writeStrBe(ByteArrayOutputStream baos, String s) {
        byte[] b = s.getBytes(StandardCharsets.UTF_8);
        int len = Math.min(b.length, 65535);
        while (len > 0 && len < b.length && (b[len] & 0xC0) == 0x80) {
            len--;
        }
        baos.write((len >> 8) & 0xFF);
        baos.write(len & 0xFF);
        baos.write(b, 0, len);
    }

    public static String getUiTreeJson() {
        if (sUiAutomation == null) return "[]";
        try {
            AccessibilityNodeInfo root = resolveActiveRoot();
            if (root == null) return "[]";
            if (!sUiDirty && sCachedUiJson != null) {
                return sCachedUiJson;
            }
            StringBuilder sb = new StringBuilder(4096);
            sb.append('[');
            Deque<AccessibilityNodeInfo> stack = new ArrayDeque<>();
            stack.push(root);
            Rect rect = new Rect();
            boolean first = true;
            int count = 0;

            while (!stack.isEmpty() && count < 400) {
                AccessibilityNodeInfo node = stack.pop();
                if (!node.isVisibleToUser()) {
                    continue;
                }
                CharSequence txt = node.getText();
                CharSequence desc = node.getContentDescription();
                String id = node.getViewIdResourceName();
                boolean clickable = node.isClickable();

                if (clickable || (txt != null && txt.length() > 0) || (desc != null && desc.length() > 0)) {
                    node.getBoundsInScreen(rect);
                    if (!first) sb.append(',');
                    first = false;
                    sb.append("{\"id\":\"");
                    appendEscaped(sb, id != null ? id : "");
                    sb.append("\",\"text\":\"");
                    appendEscaped(sb, txt != null ? txt.toString() : "");
                    sb.append("\",\"desc\":\"");
                    appendEscaped(sb, desc != null ? desc.toString() : "");
                    sb.append("\",\"clickable\":").append(clickable);
                    sb.append(",\"bounds\":[")
                      .append(rect.left).append(',').append(rect.top).append(',')
                      .append(rect.right).append(',').append(rect.bottom).append("]}");
                    count++;
                }

                for (int i = node.getChildCount() - 1; i >= 0; i--) {
                    AccessibilityNodeInfo child = node.getChild(i);
                    if (child != null) stack.push(child);
                }
            }
            sb.append(']');
            String out = sb.toString();
            sCachedUiJson = out;
            sUiDirty = false;
            return out;
        } catch (Throwable t) {
            return "[]";
        }
    }

    public static String findUiNodeJson(String query) {
        if (sUiAutomation == null || query == null || query.isEmpty()) return "[]";
        try {
            AccessibilityNodeInfo root = resolveActiveRoot();
            if (root == null) return "[]";
            String q = query.toLowerCase();
            Deque<AccessibilityNodeInfo> stack = new ArrayDeque<>();
            stack.push(root);
            Rect rect = new Rect();

            while (!stack.isEmpty()) {
                AccessibilityNodeInfo node = stack.pop();
                if (!node.isVisibleToUser()) {
                    continue;
                }
                CharSequence txt = node.getText();
                CharSequence desc = node.getContentDescription();
                String id = node.getViewIdResourceName();

                String tStr = txt != null ? txt.toString() : "";
                String dStr = desc != null ? desc.toString() : "";
                String iStr = id != null ? id : "";

                if (tStr.toLowerCase().contains(q)
                        || dStr.toLowerCase().contains(q)
                        || iStr.toLowerCase().contains(q)) {
                    node.getBoundsInScreen(rect);
                    StringBuilder sb = new StringBuilder(256);
                    sb.append("[{\"id\":\"");
                    appendEscaped(sb, iStr);
                    sb.append("\",\"text\":\"");
                    appendEscaped(sb, tStr);
                    sb.append("\",\"desc\":\"");
                    appendEscaped(sb, dStr);
                    sb.append("\",\"clickable\":").append(node.isClickable());
                    sb.append(",\"bounds\":[")
                      .append(rect.left).append(',').append(rect.top).append(',')
                      .append(rect.right).append(',').append(rect.bottom).append("]}]");
                    return sb.toString();
                }

                for (int i = node.getChildCount() - 1; i >= 0; i--) {
                    AccessibilityNodeInfo child = node.getChild(i);
                    if (child != null) stack.push(child);
                }
            }
            return "[]";
        } catch (Throwable t) {
            return "[]";
        }
    }

    private static void appendEscaped(StringBuilder sb, String s) {
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': sb.append("\\\""); break;
                case '\\': sb.append("\\\\"); break;
                case '\n': sb.append("\\n"); break;
                case '\r': sb.append("\\r"); break;
                case '\t': sb.append("\\t"); break;
                default:
                    if (c >= 0x20) sb.append(c);
            }
        }
    }
}
