package com.panoramascholarly.psgpdf;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.util.Log;
import android.webkit.MimeTypeMap;
import java.io.BufferedInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Arrays;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The documents the user picked, each with a copy in the app's own folder, because the interface
 * works on files and Android hands out addresses. {@link #take} makes the copy; {@link #publish}
 * sends a saved copy back.
 *
 * <p>{@code addresses} remembers which address a copy belongs to, across starts, so a document from
 * Recent files still saves to where it came from.
 */
final class Documents {
    /** Copies kept beyond this many are deleted, the longest unused first. */
    private static final int KEPT = 60;
    /** Longest file name kept; ext4 allows 255 bytes, and a Chinese character takes three. */
    private static final int LONGEST_NAME = 80;
    /** Begins the name of a document's old contents, beside its copy. No copy's name has a dot first. */
    private static final String KEPT_BEFORE = ".before-";

    private final Context context;
    private final ContentResolver resolver;
    private final File folder;
    private final SharedPreferences addresses;

    Documents(Context context) {
        this.context = context;
        resolver = context.getContentResolver();
        folder = new File(context.getFilesDir(), "documents");
        addresses = context.getSharedPreferences("documents", Context.MODE_PRIVATE);
    }

    /** Android's screen for a picker request ({@code psg_android::AsyncFileDialog}). */
    static Intent screen(JSONObject wish) throws JSONException {
        String[] types = types(wish.getJSONArray("extensions"));
        int access = Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION;
        switch (wish.getString("kind")) {
            case "folder":
                return new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(access);
            case "save":
                String name = wish.isNull("name") ? "document.pdf" : wish.getString("name");
                return new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(type(name))
                        .putExtra(Intent.EXTRA_TITLE, name).addFlags(access);
            case "file":
            case "files":
                return new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                        .setType(types.length == 1 ? types[0] : "*/*").putExtra(Intent.EXTRA_MIME_TYPES, types)
                        .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, "files".equals(wish.getString("kind"))).addFlags(access);
            default:
                throw new JSONException("unknown picker");
        }
    }

    private static String[] types(JSONArray extensions) throws JSONException {
        Set<String> types = new LinkedHashSet<>();
        for (int i = 0; i < extensions.length(); i++) {
            String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extensions.getString(i));
            // One kind Android has no name for: offer every file rather than hide it.
            if (type == null) return new String[] {"*/*"};
            types.add(type);
        }
        return types.isEmpty() ? new String[] {"*/*"} : types.toArray(new String[0]);
    }

    private static String type(String name) {
        String extension = name.substring(name.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension);
        return type == null ? "application/octet-stream" : type;
    }

    /** A copy of the document at {@code uri}, or an empty folder that stands for a picked one. */
    File take(Uri uri, int flags) throws IOException {
        keepAccess(uri, flags);
        if (isTree(uri)) {
            Uri root = DocumentsContract.buildDocumentUriUsingTree(uri, DocumentsContract.getTreeDocumentId(uri));
            File copy = place(uri, name(root));
            if (!copy.isDirectory() && !copy.mkdir()) throw new IOException("no room for the folder's files");
            remember(copy, uri);
            return copy;
        }
        String name = name(uri);
        if (name.indexOf('.') < 0 && "application/pdf".equals(resolver.getType(uri))) name += ".pdf";
        File copy = place(uri, name);
        File arriving = new File(copy.getParentFile(), ".arriving");
        try {
            try (InputStream in = resolver.openInputStream(uri); OutputStream out = new FileOutputStream(arriving)) {
                if (in == null) throw new FileNotFoundException(name);
                pour(in, out);
            }
            // The interface says so on Save, and offers Save As, when a file is read-only.
            if (!writable(uri, flags)) arriving.setReadOnly();
            if (!arriving.renameTo(copy)) throw new IOException("the document couldn't be copied");
        } finally {
            arriving.delete();
        }
        remember(copy, uri);
        return copy;
    }

    /** Whether {@code uri} is a picked folder: {@code DocumentsContract.isTreeUri} begins with Android 7. */
    private static boolean isTree(Uri uri) {
        List<String> path = uri.getPathSegments();
        return path.size() == 2 && "tree".equals(path.get(0));
    }

    /** Sends the saved file to the document it is a copy of; files that are none are left alone. */
    void publish(File copy) throws IOException {
        String address = addresses.getString(copy.getPath(), null);
        Uri uri = address == null ? null : Uri.parse(address);
        if (uri == null) {
            String tree = copy.getParent() == null ? null : addresses.getString(copy.getParent(), null);
            if (tree == null) return;
            // A new file in a picked folder.
            Uri root = Uri.parse(tree);
            Uri parent = DocumentsContract.buildDocumentUriUsingTree(root, DocumentsContract.getTreeDocumentId(root));
            uri = DocumentsContract.createDocument(resolver, parent, type(copy.getName()), copy.getName());
            if (uri == null) throw new IOException("the folder didn't take a new file");
            remember(copy, uri);
        }
        // Android offers no way to swap a document for another, only to write over it. So what it
        // holds is kept until all of the new contents are in.
        File before = before(copy);
        try (InputStream in = resolver.openInputStream(uri); OutputStream out = new FileOutputStream(before)) {
            if (in == null) throw new IOException("the document can't be read");
            pour(in, out);
        } catch (IOException | RuntimeException e) {
            before.delete();
            throw new IOException("the document couldn't be kept safe while saving, so it wasn't changed; use Save As", e);
        }
        try {
            write(copy, uri);
        } catch (IOException | RuntimeException e) {
            try {
                write(before, uri);
            } catch (IOException | RuntimeException again) {
                // finishSaves tries once more when the app next starts.
                e.addSuppressed(again);
                throw new IOException("the document was left incomplete; use Save As", e);
            }
            before.delete();
            if (e instanceof SecurityException) throw new IOException("Android no longer lets Panopage write this document; use Save As", e);
            throw e;
        }
        before.delete();
    }

    /** Where the old contents of {@code copy}'s document are while it is written. */
    private static File before(File copy) {
        return new File(copy.getParentFile(), KEPT_BEFORE + copy.getName());
    }

    private void write(File from, Uri uri) throws IOException {
        // "wt": write from the start and cut off what the old contents had beyond the new end.
        try (InputStream in = new FileInputStream(from); OutputStream out = resolver.openOutputStream(uri, "wt")) {
            if (out == null) throw new IOException("the document can't be written");
            pour(in, out);
        }
    }

    /**
     * Completes a document whose writing was cut off: the app was ended meanwhile, or neither the
     * new contents nor the old would go in. One that isn't cut off is left alone: another app may
     * have changed it since.
     */
    void finishSaves() {
        for (Map.Entry<String, ?> known : addresses.getAll().entrySet()) {
            File copy = new File(known.getKey());
            File before = before(copy);
            if (!before.isFile()) continue;
            Uri uri = Uri.parse(String.valueOf(known.getValue()));
            try {
                for (File whole : new File[] {copy, before}) {
                    if (!cutOff(uri, whole)) continue;
                    write(whole, uri);
                    break;
                }
                before.delete();
            } catch (IOException | RuntimeException e) {
                Log.w(MainActivity.TAG, "a document is still incomplete", e);
            }
        }
    }

    /** Whether the document holds only the beginning of {@code whole}. */
    private boolean cutOff(Uri uri, File whole) throws IOException {
        try (InputStream opened = resolver.openInputStream(uri);
                InputStream all = new BufferedInputStream(new FileInputStream(whole))) {
            if (opened == null) throw new IOException("the document can't be read");
            InputStream document = new BufferedInputStream(opened);
            for (int expected; (expected = all.read()) >= 0; ) {
                int found = document.read();
                if (found != expected) return found < 0;
            }
            return false;
        }
    }

    /** What the document at {@code uri} is called, safe to use as a file name. */
    String name(Uri uri) {
        String name = null;
        try (Cursor row = resolver.query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (row != null && row.moveToFirst()) name = row.getString(0);
        } catch (RuntimeException e) {
            // Another app's provider: anything can be wrong with it.
            Log.w(MainActivity.TAG, "a document without a name", e);
        }
        if (name == null) name = uri.getLastPathSegment();
        if (name == null) name = "document.pdf";
        name = name.replaceAll("[/\\\\\\p{Cntrl}]", "_");
        while (name.startsWith(".")) name = name.substring(1);
        if (name.length() > LONGEST_NAME) {
            // Keep the extension, and don't cut a character in two.
            int dot = name.lastIndexOf('.');
            String end = dot > 0 && name.length() - dot <= 10 ? name.substring(dot) : "";
            int cut = LONGEST_NAME - end.length();
            if (Character.isHighSurrogate(name.charAt(cut - 1))) cut--;
            name = name.substring(0, cut) + end;
        }
        return name.isEmpty() ? "document.pdf" : name;
    }

    /** Where the copy goes: where it was before, so a document isn't open twice, or a new place. */
    private File place(Uri uri, String name) throws IOException {
        for (Map.Entry<String, ?> known : addresses.getAll().entrySet()) {
            File copy = new File(known.getKey());
            if (uri.toString().equals(known.getValue()) && copy.getName().equals(name) && copy.getParentFile().isDirectory()) return copy;
        }
        File place = new File(folder, UUID.randomUUID().toString());
        if (!place.mkdirs()) throw new IOException("no room for a copy of the document");
        return new File(place, name);
    }

    private void remember(File copy, Uri uri) {
        addresses.edit().putString(copy.getPath(), uri.toString()).apply();
    }

    /** Asks to keep access after a restart. Files another app merely shared don't offer that. */
    private void keepAccess(Uri uri, int flags) {
        if ((flags & Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION) == 0) return;
        int access = flags & (Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        try {
            resolver.takePersistableUriPermission(uri, access);
        } catch (SecurityException e) {
            Log.i(MainActivity.TAG, "access to a document ends with this start");
        }
    }

    private boolean writable(Uri uri, int flags) {
        if ((flags & Intent.FLAG_GRANT_WRITE_URI_PERMISSION) == 0) return false;
        if (!DocumentsContract.isDocumentUri(context, uri)) return true;
        try (Cursor row = resolver.query(uri, new String[] {DocumentsContract.Document.COLUMN_FLAGS}, null, null, null)) {
            return row == null || !row.moveToFirst() || (row.getInt(0) & DocumentsContract.Document.FLAG_SUPPORTS_WRITE) != 0;
        } catch (RuntimeException e) {
            return true; // Saving will tell.
        }
    }

    /** Deletes the longest unused copies. A copy is never the only one: a save that didn't reach
     * its document is reported, and the interface keeps those changes in its recovery folder. */
    void tidy() {
        File[] places = folder.listFiles();
        if (places == null || places.length <= KEPT) return;
        Arrays.sort(places, (a, b) -> Long.compare(a.lastModified(), b.lastModified()));
        SharedPreferences.Editor forget = addresses.edit();
        for (File place : Arrays.copyOf(places, places.length - KEPT)) {
            for (String copy : addresses.getAll().keySet()) {
                if (copy.startsWith(place.getPath() + "/")) forget.remove(copy);
            }
            delete(place);
        }
        forget.apply();
    }

    static void delete(File file) {
        File[] inside = file.listFiles();
        if (inside != null) for (File f : inside) delete(f);
        if (file.exists() && !file.delete()) Log.w(MainActivity.TAG, "an old copy stays");
    }

    static void pour(InputStream in, OutputStream out) throws IOException {
        byte[] buffer = new byte[1 << 16];
        for (int n; (n = in.read(buffer)) >= 0; ) out.write(buffer, 0, n);
    }
}
