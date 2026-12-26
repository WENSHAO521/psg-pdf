package com.panoramascholarly.psgpdf;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.List;
import java.util.UUID;

/**
 * What other apps may read, one file at a time: the picture last copied, and copies of shared
 * documents. Android passes both as addresses, {@code content://…/<folder>/<id>/<name>}. Android's
 * installer reads a downloaded update where it is, {@code content://…/update/<name>}.
 */
public final class LentFiles extends ContentProvider {
    static final String PICTURES = "clipboard";
    static final String DOCUMENTS = "share";
    static final String PACKAGE = "application/vnd.android.package-archive";
    private static final String UPDATES = "update";
    /** Where the updater keeps what it downloads (vendor/craft-update, {@code Paths::downloads}). */
    private static final String DOWNLOADS = ".cache/psg-pdf/downloads";
    private static final String AUTHORITY = "com.panoramascholarly.psgpdf.files";
    /** The app a document was shared with has read it by then. */
    private static final long KEPT = 24 * 60 * 60 * 1000L;

    /** A new file called {@code name} to lend. Pictures before it are deleted, and old documents. */
    static File next(Context context, String folder, String name) throws IOException {
        File all = new File(context.getCacheDir(), folder);
        File[] old = all.listFiles();
        if (old != null) {
            for (File one : old) {
                if (folder.equals(PICTURES) || System.currentTimeMillis() - one.lastModified() > KEPT) delete(one);
            }
        }
        File own = new File(all, UUID.randomUUID().toString());
        if (!own.mkdirs()) throw new IOException("no room for " + name);
        return new File(own, new File(name).getName());
    }

    private static void delete(File folder) {
        File[] files = folder.listFiles();
        if (files != null) for (File file : files) file.delete();
        folder.delete();
    }

    static Uri address(File file) {
        File own = file.getParentFile();
        return new Uri.Builder().scheme("content").authority(AUTHORITY).appendPath(own.getParentFile().getName())
                .appendPath(own.getName()).appendPath(file.getName()).build();
    }

    /** The address of a downloaded update, for Android's installer. */
    static Uri update(Context context, File downloaded) throws IOException {
        File here = update(context, downloaded.getName());
        if (!here.getCanonicalFile().equals(downloaded.getCanonicalFile())) throw new IOException("not an update: " + downloaded);
        return new Uri.Builder().scheme("content").authority(AUTHORITY).appendPath(UPDATES).appendPath(here.getName()).build();
    }

    private static File update(Context context, String name) throws FileNotFoundException {
        if (!name.matches("[0-9A-Za-z][0-9A-Za-z._-]*\\.apk")) throw new FileNotFoundException(name);
        return new File(new File(context.getFilesDir(), DOWNLOADS), name);
    }

    /** The file at an address we made: never another one. */
    private File file(Uri uri) throws FileNotFoundException {
        List<String> parts = uri.getPathSegments();
        if (parts.size() == 2 && parts.get(0).equals(UPDATES)) return update(getContext(), parts.get(1));
        boolean ours = parts.size() == 3 && (parts.get(0).equals(PICTURES) || parts.get(0).equals(DOCUMENTS))
                && parts.get(1).matches("[0-9a-f-]{36}") && !parts.get(2).contains("/") && !parts.get(2).equals("..");
        if (!ours) throw new FileNotFoundException();
        return new File(new File(new File(getContext().getCacheDir(), parts.get(0)), parts.get(1)), parts.get(2));
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!"r".equals(mode)) throw new FileNotFoundException();
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        switch (uri.getPathSegments().get(0)) {
            case PICTURES:
                return "image/png";
            case UPDATES:
                return PACKAGE;
            default:
                return "application/pdf";
        }
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    /** The name and size, which the other app shows. */
    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] values, String order) {
        MatrixCursor answer = new MatrixCursor(new String[] {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
        try {
            File file = file(uri);
            answer.addRow(new Object[] {file.getName(), file.length()});
        } catch (FileNotFoundException e) {
            // No rows: there is no such file.
        }
        return answer;
    }

    @Override
    public Uri insert(Uri uri, ContentValues values) {
        return null;
    }

    @Override
    public int delete(Uri uri, String where, String[] values) {
        return 0;
    }

    @Override
    public int update(Uri uri, ContentValues values, String where, String[] with) {
        return 0;
    }
}
