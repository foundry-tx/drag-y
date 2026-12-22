package io.github.foundrytx.dragy;

import android.content.ContentResolver;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.util.Log;

import com.google.androidgamesdk.GameActivity;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Locale;

/**
 * The only Java in Drag-y. The app itself is Rust (src/app.rs); this activity exists because Android hands the
 * result of a file picker back to Java, and because it runs the Storage Access Framework for us:
 *
 *  - open:  pickBook() -> system picker -> the book is copied to files/imports/ -> nativeOnBook(path)
 *  - save:  exportFiles() -> save dialog (one file) or folder picker (several) -> files copied there
 *
 * The native* methods are implemented in src/android.rs.
 */
public class MainActivity extends GameActivity {
    private static final String TAG = "drag-y";
    private static final int REQ_BOOK = 4001;
    private static final int REQ_FOLDER = 4002;
    private static final int REQ_FILE = 4003;

    static {
        System.loadLibrary("chapter_splitter");
    }

    private static native void nativeOnBook(String path);

    /** count < 0: cancelled; error != null: failed. */
    private static native void nativeOnExported(int count, String error);

    private static native void nativeOnError(String message);

    private String pendingFolderName;
    private String[] pendingFiles;
    private int importCounter = 0;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        handleIntent(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleIntent(intent);
    }

    // ------------------------------------------------------------------ called from Rust (via JNI)

    /** Show the system file picker for a PDF or EPUB. */
    public void pickBook() {
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"application/pdf", "application/epub+zip"});
                startActivityForResult(intent, REQ_BOOK);
            } catch (Exception e) {
                nativeOnError("Could not open the file picker: " + e);
            }
        });
    }

    /** One file: a save dialog. Several: a folder picker, and a new folder called folderName is made inside it. */
    public void exportFiles(String folderName, String[] files) {
        runOnUiThread(() -> {
            pendingFolderName = folderName;
            pendingFiles = files;
            try {
                if (files.length == 1) {
                    Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
                    intent.addCategory(Intent.CATEGORY_OPENABLE);
                    intent.setType("application/pdf");
                    intent.putExtra(Intent.EXTRA_TITLE, new File(files[0]).getName());
                    startActivityForResult(intent, REQ_FILE);
                } else {
                    startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), REQ_FOLDER);
                }
            } catch (Exception e) {
                nativeOnError("Could not open the save dialog: " + e);
            }
        });
    }

    // ------------------------------------------------------------------ results

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        boolean ok = resultCode == RESULT_OK && data != null && data.getData() != null;
        if (requestCode == REQ_BOOK) {
            if (ok) {
                importBook(data.getData());
            }
            return;
        }
        if (requestCode != REQ_FILE && requestCode != REQ_FOLDER) {
            return;
        }
        if (!ok) {
            nativeOnExported(-1, null);
            return;
        }
        final Uri target = data.getData();
        final String[] files = pendingFiles;
        final String folder = pendingFolderName;
        final boolean single = requestCode == REQ_FILE;
        new Thread(() -> {
            try {
                int count = single ? copyOne(files[0], target) : copyAll(files, target, folder);
                for (String f : files) {
                    //noinspection ResultOfMethodCallIgnored
                    new File(f).delete();
                }
                nativeOnExported(count, null);
            } catch (Exception e) {
                Log.e(TAG, "export failed", e);
                nativeOnExported(0, String.valueOf(e.getMessage()));
            }
        }, "drag-y-export").start();
    }

    private int copyOne(String file, Uri target) throws IOException {
        copyFile(new File(file), target);
        return 1;
    }

    private int copyAll(String[] files, Uri tree, String folderName) throws IOException {
        ContentResolver resolver = getContentResolver();
        Uri parent = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree));
        Uri dir = parent;
        if (folderName != null && !folderName.isEmpty()) {
            dir = DocumentsContract.createDocument(resolver, parent, DocumentsContract.Document.MIME_TYPE_DIR, folderName);
            if (dir == null) {
                throw new IOException("could not create the folder \"" + folderName + "\" there");
            }
        }
        for (String path : files) {
            File file = new File(path);
            Uri doc = DocumentsContract.createDocument(resolver, dir, "application/pdf", file.getName());
            if (doc == null) {
                throw new IOException("could not create " + file.getName() + " there");
            }
            copyFile(file, doc);
        }
        return files.length;
    }

    private void copyFile(File from, Uri to) throws IOException {
        try (InputStream in = new java.io.FileInputStream(from); OutputStream out = getContentResolver().openOutputStream(to, "w")) {
            if (out == null) {
                throw new IOException("cannot write to the chosen place");
            }
            copy(in, out);
        }
    }

    // ------------------------------------------------------------------ opening books

    /** "Open with" / "Share" from another app. */
    private void handleIntent(Intent intent) {
        if (intent == null) {
            return;
        }
        Uri uri = null;
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            uri = intent.getData();
        } else if (Intent.ACTION_SEND.equals(intent.getAction())) {
            uri = intent.getParcelableExtra(Intent.EXTRA_STREAM);
        }
        if (uri != null) {
            importBook(uri);
            setIntent(new Intent(Intent.ACTION_MAIN)); // handled; don't open it again after a restart
        }
    }

    /** Copy a picked book into private storage (MuPDF needs a real file) and tell Rust where it is. */
    private void importBook(final Uri uri) {
        new Thread(() -> {
            try {
                ContentResolver resolver = getContentResolver();
                String name = displayName(uri, resolver.getType(uri));
                File dir = new File(new File(getFilesDir(), "imports"), System.currentTimeMillis() + "-" + (importCounter++));
                if (!dir.mkdirs() && !dir.isDirectory()) {
                    throw new IOException("cannot create " + dir);
                }
                File out = new File(dir, name);
                try (InputStream in = resolver.openInputStream(uri); OutputStream os = new java.io.FileOutputStream(out)) {
                    if (in == null) {
                        throw new IOException("cannot read the chosen file");
                    }
                    copy(in, os);
                }
                nativeOnBook(out.getAbsolutePath());
            } catch (Exception e) {
                Log.e(TAG, "import failed", e);
                nativeOnError("Could not read that file: " + e.getMessage());
            }
        }, "drag-y-import").start();
    }

    /** A safe file name that ends in .pdf or .epub (MuPDF decides the format from the extension). */
    private String displayName(Uri uri, String mime) {
        String name = null;
        try (Cursor c = getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                name = c.getString(0);
            }
        } catch (Exception ignored) {
            // fall back to the last path segment
        }
        if (name == null || name.isEmpty()) {
            name = uri.getLastPathSegment();
        }
        if (name == null || name.isEmpty()) {
            name = "book";
        }
        name = name.replaceAll("[\\\\/:*?\"<>|\\p{Cntrl}]", "_");
        String lower = name.toLowerCase(Locale.ROOT);
        if (!lower.endsWith(".pdf") && !lower.endsWith(".epub")) {
            name += (mime != null && mime.contains("epub")) ? ".epub" : ".pdf";
        }
        return name;
    }

    private static void copy(InputStream in, OutputStream out) throws IOException {
        byte[] buffer = new byte[64 * 1024];
        int n;
        while ((n = in.read(buffer)) > 0) {
            out.write(buffer, 0, n);
        }
        out.flush();
    }
}
