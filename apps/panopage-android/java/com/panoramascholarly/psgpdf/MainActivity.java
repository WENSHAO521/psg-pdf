package com.panoramascholarly.psgpdf;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.print.PrintAttributes;
import android.print.PrintManager;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Log;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.inputmethod.InputMethodManager;
import android.widget.FrameLayout;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Panopage's window. The interface is Rust (apps/panopage-android/src) and draws everything; this
 * class does what only Java can: Android's document screens, the keyboard, the clipboard, the
 * print screen, and files other apps hand over. See docs/android.md.
 *
 * <p>{@link #request} is called from Rust threads. It never waits for the main thread, which itself
 * waits for Rust when the window goes away: work for the main thread is posted.
 */
public final class MainActivity extends NativeActivity {
    static final String TAG = "Panopage";

    static {
        System.loadLibrary("panopage");
    }

    private final ExecutorService files = Executors.newSingleThreadExecutor();
    private Documents documents;
    private ClipboardManager clipboard;
    private InputMethodManager keyboard;
    private TypingView typing;

    /** Tells the interface something, as one JSON object with an {@code event}. */
    private native void tell(String message);

    void tell(JSONObject message) {
        tell(message.toString());
    }

    @Override
    protected void onCreate(Bundle saved) {
        try {
            // Where Rust keeps settings, recovery copies and temporary files. Set before the
            // library's own thread starts, in super.onCreate.
            Os.setenv("HOME", getFilesDir().getPath(), true);
            Os.setenv("TMPDIR", getCacheDir().getPath(), true);
            Os.setenv("PDFCRAFT_MODELS", new File(getFilesDir(), "models").getPath(), true);
            // Auto interface language, paper size and units are read from here, as on Linux.
            // The emulator test's way in (packaging/android/emulator_test.py): a debuggable package
            // only, which no release is, and only when asked.
            boolean debuggable = (getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0;
            if (debuggable && getIntent().getBooleanExtra("control", false)) {
                Os.setenv("PANOPAGE_CONTROL", new File(getFilesDir(), "control.json").getPath(), true);
            }
            Os.setenv("LANG", posix(Locale.getDefault()), true);
        } catch (ErrnoException e) {
            Log.e(TAG, "no folders for the app", e);
        }
        documents = new Documents(this);
        clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        keyboard = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        tell(event("hello"));
        tellTextScale(getResources().getConfiguration());
        super.onCreate(saved);
        typing = new TypingView(this);
        addContentView(typing, new FrameLayout.LayoutParams(1, 1));
        followInsets();
        files.execute(documents::finishSaves);
        // Android gives a remade activity its first file again; that one is open already.
        if (saved == null) open(getIntent());
        files.execute(documents::tidy);
        files.execute(this::unpackModels);
    }

    /** {@code zh-Hant-HK} as {@code zh_HK.UTF-8}. A region that doesn't say the script gives way to it. */
    private static String posix(Locale locale) {
        String region = locale.getCountry();
        if ("zh".equals(locale.getLanguage())) {
            boolean traditional = region.matches("TW|HK|MO");
            if ("Hant".equals(locale.getScript()) && !traditional) region = "TW";
            if ("Hans".equals(locale.getScript()) && traditional || region.isEmpty()) region = "CN";
        }
        return locale.getLanguage() + (region.isEmpty() ? "" : "_" + region) + ".UTF-8";
    }

    /** Text recognition reads its models from files; a new version of the app may bring new ones. */
    private void unpackModels() {
        File folder = new File(getFilesDir(), "models");
        File version = new File(folder, "version-" + new File(getPackageCodePath()).lastModified());
        if (version.exists()) return;
        try {
            Documents.delete(folder);
            if (!folder.mkdirs()) throw new IOException("no room for the models");
            String[] names = getAssets().list("models");
            if (names != null) {
                for (String name : names) {
                    try (InputStream in = getAssets().open("models/" + name); OutputStream out = new FileOutputStream(new File(folder, name))) {
                        Documents.pour(in, out);
                    }
                }
            }
            if (!version.createNewFile()) throw new IOException("the models' mark wasn't written");
        } catch (IOException e) {
            Log.w(TAG, "text recognition has no models", e);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        open(intent);
    }

    @Override
    public void onConfigurationChanged(Configuration configuration) {
        super.onConfigurationChanged(configuration);
        tellTextScale(configuration);
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        // The interface can't start twice in one process. Its settings and recovery copies were
        // written when the window went away.
        Process.killProcess(Process.myPid());
    }

    static JSONObject event(String name, Object... pairs) {
        JSONObject message = new JSONObject();
        try {
            message.put("event", name);
            for (int i = 0; i + 1 < pairs.length; i += 2) message.put((String) pairs[i], pairs[i + 1]);
        } catch (JSONException e) {
            Log.e(TAG, "message " + name, e);
        }
        return message;
    }

    private void tellTextScale(Configuration configuration) {
        tell(event("text_scale", "scale", configuration.fontScale));
        tell(event("density", "scale", configuration.densityDpi / 160f));
    }

    // ---- The window's edges -------------------------------------------------------------------

    /**
     * Draw behind the system bars, and tell the interface what they and the keyboard cover. Android 5
     * can't draw dark icons on a light bar, so there the bars stay outside the window, in the theme's
     * dark colour, and only the keyboard covers anything.
     */
    @SuppressWarnings("deprecation") // The replacements begin with Android 11.
    private void followInsets() {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            getWindow().setDecorFitsSystemWindows(false);
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
        decor.setOnApplyWindowInsetsListener((view, insets) -> {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                Insets all = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                tellInsets(all.left, all.top, all.right, all.bottom);
            } else {
                tellInsets(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(), insets.getSystemWindowInsetRight(),
                        insets.getSystemWindowInsetBottom());
            }
            return view.onApplyWindowInsets(insets);
        });
        decor.requestApplyInsets();
    }

    private void tellInsets(int left, int top, int right, int bottom) {
        tell(event("insets", "left", left, "top", top, "right", right, "bottom", bottom));
    }

    @SuppressWarnings("deprecation")
    private void colourBars(boolean dark) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowInsetsController bars = getWindow().getInsetsController();
            int darkIcons = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            if (bars != null) bars.setSystemBarsAppearance(dark ? 0 : darkIcons, darkIcons);
        } else {
            // The flags have no effect before Android 6 (clock) and 8 (Back, Home).
            View decor = getWindow().getDecorView();
            int darkIcons = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
            int now = decor.getSystemUiVisibility();
            decor.setSystemUiVisibility(dark ? now & ~darkIcons : now | darkIcons);
        }
    }

    // ---- Requests from the interface ---------------------------------------------------------

    /** Runs one request, {@code {op, args}}; answers {@code {value}} or {@code {error}}. */
    String request(String message) {
        JSONObject answer = new JSONObject();
        try {
            try {
                JSONObject request = new JSONObject(message);
                JSONObject args = request.optJSONObject("args");
                answer.put("value", run(request.getString("op"), args == null ? new JSONObject() : args));
            } catch (Exception e) {
                // Whatever failed, the interface shows it and keeps the document open.
                Log.w(TAG, "request failed", e);
                String why = e.getLocalizedMessage();
                answer.put("error", why == null ? e.getClass().getSimpleName() : why);
            }
        } catch (JSONException e) {
            return "{\"error\":\"no answer\"}";
        }
        return answer.toString();
    }

    private Object run(String op, JSONObject args) throws Exception {
        switch (op) {
            case "pick":
                Intent screen = Documents.screen(args);
                int id = args.getInt("id");
                runOnUiThread(() -> pick(screen, id));
                break;
            case "refresh":
                documents.refresh(new File(args.getString("path")));
                break;
            case "publish":
                documents.publish(new File(args.getString("path")));
                break;
            case "print":
                File pdf = new File(args.getString("path"));
                String title = args.getString("title");
                runOnUiThread(() -> print(pdf, title));
                break;
            case "share_file":
                return new JSONObject().put("path", LentFiles.next(this, LentFiles.DOCUMENTS, args.getString("name")).getPath());
            case "share":
                Uri shared = LentFiles.address(new File(args.getString("path")));
                runOnUiThread(() -> share(shared));
                break;
            case "can_install":
                // The installer of Android 5 and 6 can't read an app's private file.
                return Build.VERSION.SDK_INT >= Build.VERSION_CODES.N;
            case "install":
                // On this thread, any may start a screen: so a device without an installer is the answer.
                install(LentFiles.update(this, new File(args.getString("path"))));
                break;
            case "keyboard":
                boolean shown = args.getBoolean("shown");
                runOnUiThread(() -> showKeyboard(shown));
                break;
            case "bars":
                boolean dark = args.getBoolean("dark");
                runOnUiThread(() -> colourBars(dark));
                break;
            case "background":
                runOnUiThread(() -> moveTaskToBack(true));
                break;
            case "clipboard_text":
                return new JSONObject().put("text", clipboardText());
            case "clipboard_set_text":
                String text = args.getString("text");
                String html = args.isNull("html") ? null : args.getString("html");
                clipboard.setPrimaryClip(html == null ? ClipData.newPlainText(TAG, text) : ClipData.newHtmlText(TAG, text, html));
                break;
            case "clipboard_image":
                return new JSONObject().put("path", clipboardImage());
            case "clipboard_image_file":
                return new JSONObject().put("path", LentFiles.next(this, LentFiles.PICTURES, "picture.png").getPath());
            case "clipboard_set_image":
                Uri image = LentFiles.address(new File(args.getString("path")));
                clipboard.setPrimaryClip(ClipData.newUri(getContentResolver(), TAG, image));
                break;
            case "secret_save":
                Secrets.save(this, args.getString("id"), args.getString("secret"));
                break;
            case "secret_load":
                return new JSONObject().put("secret", Secrets.load(this, args.getString("id")));
            case "secret_delete":
                Secrets.delete(this, args.getString("id"));
                break;
            default:
                throw new IllegalArgumentException("unknown request " + op);
        }
        return JSONObject.NULL;
    }

    /** Android's list of apps to hand the document to. */
    private void share(Uri document) {
        Intent send = new Intent(Intent.ACTION_SEND).setType("application/pdf").putExtra(Intent.EXTRA_STREAM, document)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        // The list itself shows the name, and passes the permission on.
        send.setClipData(ClipData.newRawUri("", document));
        Intent list = Intent.createChooser(send, null);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
            list.putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, new ComponentName[] {getComponentName()});
        }
        startActivity(list);
    }

    /** Android's installer. It asks the user, and first to let Panopage install, and then closes Panopage. */
    @SuppressWarnings("deprecation") // Its successor shows nothing when it is done: no way back into the app.
    private void install(Uri update) throws IOException {
        Intent installer = new Intent(Intent.ACTION_INSTALL_PACKAGE).setDataAndType(update, LentFiles.PACKAGE)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        try {
            startActivity(installer);
        } catch (RuntimeException e) {
            throw new IOException("Android's installer didn't open here; install Panopage from its release page instead", e);
        }
    }

    // ---- Documents ---------------------------------------------------------------------------

    private void pick(Intent screen, int id) {
        try {
            startActivityForResult(screen, id);
        } catch (RuntimeException e) {
            // A device with no document screen at all (some televisions).
            Log.e(TAG, "no file picker", e);
            tellPicked(id, new ArrayList<>());
        }
    }

    @Override
    protected void onActivityResult(int id, int result, Intent data) {
        super.onActivityResult(id, result, data);
        if (result != RESULT_OK || data == null) {
            tellPicked(id, new ArrayList<>());
            return;
        }
        List<Uri> chosen = new ArrayList<>();
        if (data.getClipData() != null) {
            for (int i = 0; i < data.getClipData().getItemCount(); i++) chosen.add(data.getClipData().getItemAt(i).getUri());
        } else if (data.getData() != null) {
            chosen.add(data.getData());
        }
        files.execute(() -> {
            List<String> paths = new ArrayList<>();
            for (Uri uri : chosen) {
                try {
                    paths.add(documents.take(uri, data.getFlags()).getPath());
                } catch (IOException | RuntimeException e) {
                    tellFailed(uri, e);
                }
            }
            tellPicked(id, paths);
        });
    }

    private void tellPicked(int id, List<String> paths) {
        tell(event("picked", "id", id, "paths", new JSONArray(paths)));
    }

    private void tellFailed(Uri uri, Exception e) {
        Log.w(TAG, "couldn't read a document", e);
        String why = e.getLocalizedMessage();
        tell(event("open_failed", "name", documents.name(uri), "error", why == null ? e.getClass().getSimpleName() : why));
    }

    /** A PDF another app asked Panopage to view, edit or take. */
    @SuppressWarnings("deprecation") // The typed getParcelableExtra begins with Android 13.
    private void open(Intent intent) {
        if (intent == null || intent.getAction() == null) return;
        Uri uri;
        switch (intent.getAction()) {
            case Intent.ACTION_VIEW:
            case Intent.ACTION_EDIT:
                uri = intent.getData();
                break;
            case Intent.ACTION_SEND:
                uri = intent.getParcelableExtra(Intent.EXTRA_STREAM);
                break;
            default:
                return;
        }
        // Only another app's document: a file:// address could name one of our own files.
        if (uri == null || !"content".equals(uri.getScheme())) return;
        int flags = intent.getFlags();
        files.execute(() -> {
            try {
                tell(event("open", "path", documents.take(uri, flags).getPath()));
            } catch (IOException | RuntimeException e) {
                tellFailed(uri, e);
            }
        });
    }

    // ---- Keyboard, clipboard, printing ---------------------------------------------------------

    private void showKeyboard(boolean shown) {
        if (shown) {
            typing.start();
            keyboard.showSoftInput(typing, 0);
        } else {
            typing.stop();
            keyboard.hideSoftInputFromWindow(typing.getWindowToken(), 0);
        }
    }

    InputMethodManager keyboard() {
        return keyboard;
    }

    private Object clipboardText() {
        ClipData clip = clipboard.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) return JSONObject.NULL;
        ClipDescription kind = clip.getDescription();
        // coerceToText would turn a picture into its address.
        if (!kind.hasMimeType("text/*")) return JSONObject.NULL;
        CharSequence text = clip.getItemAt(0).coerceToText(this);
        return text == null ? JSONObject.NULL : text.toString();
    }

    private Object clipboardImage() throws IOException {
        ClipData clip = clipboard.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0 || !clip.getDescription().hasMimeType("image/*")) return JSONObject.NULL;
        Uri uri = clip.getItemAt(0).getUri();
        if (uri == null) return JSONObject.NULL;
        Bitmap image;
        try (InputStream in = getContentResolver().openInputStream(uri)) {
            image = BitmapFactory.decodeStream(in);
        }
        if (image == null) return JSONObject.NULL;
        File copy = File.createTempFile("clipboard", ".png", getCacheDir());
        try (OutputStream out = new FileOutputStream(copy)) {
            image.compress(Bitmap.CompressFormat.PNG, 100, out);
        }
        return copy.getPath();
    }

    private void print(File pdf, String title) {
        PrintManager printing = (PrintManager) getSystemService(Context.PRINT_SERVICE);
        if (printing == null) return;
        // Android's screen keeps the adapter until the job is sent, so each job has its own file.
        printing.print(title, new PrintJob(pdf, title), new PrintAttributes.Builder().build());
    }
}
