package com.panoramascholarly.psgpdf;

import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** The print-ready PDF for Android's print screen: laid out already, so it is only copied. */
final class PrintJob extends PrintDocumentAdapter {
    private final File pdf;
    private final String title;

    PrintJob(File pdf, String title) {
        this.pdf = pdf;
        this.title = title;
    }

    @Override
    public void onLayout(PrintAttributes before, PrintAttributes now, CancellationSignal cancel, LayoutResultCallback done, Bundle extras) {
        if (cancel.isCanceled()) {
            done.onLayoutCancelled();
            return;
        }
        done.onLayoutFinished(new PrintDocumentInfo.Builder(title).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT)
                .setPageCount(PrintDocumentInfo.PAGE_COUNT_UNKNOWN).build(), false);
    }

    @Override
    public void onWrite(PageRange[] pages, ParcelFileDescriptor to, CancellationSignal cancel, WriteResultCallback done) {
        try (InputStream in = new FileInputStream(pdf); OutputStream out = new ParcelFileDescriptor.AutoCloseOutputStream(to)) {
            Documents.pour(in, out);
        } catch (IOException e) {
            done.onWriteFailed(e.getLocalizedMessage());
            return;
        }
        done.onWriteFinished(new PageRange[] {PageRange.ALL_PAGES});
    }

    @Override
    public void onFinish() {
        pdf.delete();
    }
}
