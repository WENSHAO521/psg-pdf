package com.panoramascholarly.psgpdf;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.UUID;

/** The picture last copied, for the app it is pasted into. Android passes pictures as addresses. */
public final class ClipboardFiles extends ContentProvider {
    private static final String AUTHORITY = "com.panoramascholarly.psgpdf.clipboard";

    private static File folder(Context context) {
        return new File(context.getCacheDir(), "clipboard");
    }

    /** A new file for a picture about to be copied; the one before is deleted. */
    static File next(Context context) throws IOException {
        File folder = folder(context);
        if (!folder.isDirectory() && !folder.mkdirs()) throw new IOException("no room for the picture");
        File[] old = folder.listFiles();
        if (old != null) for (File file : old) file.delete();
        return new File(folder, UUID.randomUUID() + ".png");
    }

    static Uri address(File picture) {
        return new Uri.Builder().scheme("content").authority(AUTHORITY).appendPath(picture.getName()).build();
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        String name = uri.getLastPathSegment();
        // Only a name we made: never a path out of the folder.
        if (!"r".equals(mode) || name == null || !name.matches("[0-9a-f-]{36}\\.png")) throw new FileNotFoundException();
        return ParcelFileDescriptor.open(new File(folder(getContext()), name), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public String getType(Uri uri) {
        return "image/png";
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] values, String order) {
        return null;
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
