package online.sayedportfolio.raff;

import android.app.Activity;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.database.MatrixCursor;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.net.Uri;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.os.Build;
import android.os.ParcelFileDescriptor;
import android.provider.Settings;
import android.os.Bundle;
import android.os.Environment;
import android.provider.MediaStore;
import android.util.Base64;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.view.View;
import android.view.Window;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayDeque;
import java.util.HashSet;
import java.util.Set;
import java.util.UUID;

public class MainActivity extends Activity {
    private WebView web;
    private File booksDir;
    private static final int PICK = 42;
    private static final int PICK_FOLDER = 43;
    private static final int PICK_FILES = 44;
    private ValueCallback<Uri[]> fileChooserCallback;
    private File pendingApk;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        requestWindowFeature(Window.FEATURE_NO_TITLE);
        booksDir = new File(getFilesDir(), "books");
        if (!booksDir.exists()) booksDir.mkdirs();

        web = new WebView(this);
        web.setBackgroundColor(0xFF0D0D0D);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(true);
        s.setAllowContentAccess(true);
        s.setBuiltInZoomControls(false);
        s.setDisplayZoomControls(false);
        s.setSupportZoom(false);
        s.setLoadWithOverviewMode(true);
        s.setUseWideViewPort(true);
        web.setWebChromeClient(new WebChromeClient() {
            // <input type=file> (create-PDF / images-to-PDF image picker)
            @Override
            public boolean onShowFileChooser(WebView view,
                    ValueCallback<Uri[]> callback,
                    FileChooserParams params) {
                if (fileChooserCallback != null) {
                    fileChooserCallback.onReceiveValue(null);
                }
                fileChooserCallback = callback;
                Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                i.addCategory(Intent.CATEGORY_OPENABLE);
                String[] types = params.getAcceptTypes();
                if (types != null && types.length > 0 && types[0] != null
                        && !types[0].isEmpty()) {
                    i.setType(types[0]);
                    if (types.length > 1) i.putExtra(Intent.EXTRA_MIME_TYPES, types);
                } else {
                    i.setType("*/*");
                }
                if (params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE) {
                    i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                }
                try {
                    startActivityForResult(i, PICK_FILES);
                    return true;
                } catch (Exception e) {
                    fileChooserCallback = null;
                    return false;
                }
            }
        });
        web.addJavascriptInterface(new Bridge(), "Android");
        web.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                Uri uri = request.getUrl();
                if ("raff.local".equals(uri.getHost())) {
                    String path = uri.getPath();
                    try {
                        if (path != null && path.startsWith("/book/")) {
                            String id = Uri.decode(path.substring(6));
                            File f = new File(booksDir, id);
                            if (f.exists() && f.getCanonicalPath().startsWith(booksDir.getCanonicalPath())) {
                                String mime = id.toLowerCase().endsWith(".pdf")
                                        ? "application/pdf" : "application/epub+zip";
                                WebResourceResponse r = new WebResourceResponse(
                                        mime, null, new FileInputStream(f));
                                java.util.Map<String, String> h = new java.util.HashMap<>();
                                h.put("Access-Control-Allow-Origin", "*");
                                h.put("Content-Length", String.valueOf(f.length()));
                                r.setResponseHeaders(h);
                                return r;
                            }
                        } else if (path != null && path.startsWith("/lib/")) {
                            File otaLib = new File(getFilesDir(), "ota/lib/" + path.substring(5));
                            InputStream in = otaLib.exists()
                                    ? new FileInputStream(otaLib)
                                    : getAssets().open("lib/" + path.substring(5));
                            WebResourceResponse r = new WebResourceResponse(
                                    "application/javascript", "utf-8", in);
                            java.util.Map<String, String> h = new java.util.HashMap<>();
                            h.put("Access-Control-Allow-Origin", "*");
                            r.setResponseHeaders(h);
                            return r;
                        }
                    } catch (Exception e) {
                        return new WebResourceResponse("text/plain", "utf-8", null);
                    }
                }
                return null;
            }
        });
        setContentView(web);
        File otaIndex = new File(getFilesDir(), "ota/index.html");
        web.loadUrl(otaIndex.exists()
                ? "file://" + otaIndex.getAbsolutePath()
                : "file:///android_asset/index.html");

        Intent intent = getIntent();
        if (intent != null && Intent.ACTION_VIEW.equals(intent.getAction()) && intent.getData() != null) {
            final Uri data = intent.getData();
            web.postDelayed(() -> importUri(data, true), 1200);
        }
    }

    private String displayName(Uri uri) {
        String name = null;
        try (Cursor c = getContentResolver().query(uri, null, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (i >= 0) name = c.getString(i);
            }
        } catch (Exception ignored) {}
        if (name == null) {
            String p = uri.getLastPathSegment();
            name = p == null ? "book" : p;
        }
        return name;
    }

    private JSONObject importUri(Uri uri, boolean open) {
        try {
            String name = displayName(uri);
            String lower = name.toLowerCase();
            String ext = lower.endsWith(".epub") ? ".epub" : ".pdf";
            String id = UUID.randomUUID().toString().replace("-", "") + ext;
            File out = new File(booksDir, id);
            try (InputStream in = getContentResolver().openInputStream(uri);
                 OutputStream os = new FileOutputStream(out)) {
                if (in == null) return null;
                byte[] buf = new byte[65536];
                int n;
                while ((n = in.read(buf)) > 0) os.write(buf, 0, n);
            }
            JSONObject o = new JSONObject();
            o.put("id", id);
            o.put("name", name);
            o.put("size", out.length());
            o.put("added", System.currentTimeMillis());
            // persist display name in sidecar
            try (FileOutputStream os = new FileOutputStream(new File(booksDir, id + ".name"))) {
                os.write(name.getBytes("UTF-8"));
            }
            if (open) {
                final String json = o.toString();
                runOnUiThread(() -> web.evaluateJavascript(
                        "window.onBookOpened && window.onBookOpened(" + JSONObject.quote(json) + ")", null));
            }
            return o;
        } catch (Exception e) {
            runOnUiThread(() -> Toast.makeText(this, "Import failed: " + e.getMessage(), Toast.LENGTH_LONG).show());
            return null;
        }
    }

    private SharedPreferences prefs() {
        return getSharedPreferences("raff", MODE_PRIVATE);
    }

    private String folderName(Uri treeUri) {
        String name = null;
        try {
            String docId = DocumentsContract.getTreeDocumentId(treeUri);
            Uri docUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, docId);
            try (Cursor c = getContentResolver().query(docUri,
                    new String[]{DocumentsContract.Document.COLUMN_DISPLAY_NAME}, null, null, null)) {
                if (c != null && c.moveToFirst()) name = c.getString(0);
            }
        } catch (Exception ignored) {}
        if (name == null || name.isEmpty()) name = "Books folder";
        return name;
    }

    // Scan the chosen folder (recursively) and copy new PDF/EPUB books in.
    // Already-imported documents (by document id + size) are skipped, so
    // rescanning after adding books to the folder only brings the new ones.
    private JSONObject scanFolder() {
        JSONObject result = new JSONObject();
        int added = 0, total = 0;
        try {
            String uriStr = prefs().getString("folderUri", null);
            if (uriStr == null) {
                result.put("error", "no-folder");
                return result;
            }
            Uri treeUri = Uri.parse(uriStr);
            Set<String> imported = new HashSet<>(
                    prefs().getStringSet("folderImported", new HashSet<String>()));
            // existing books by name+size, to avoid duplicates from manual import
            Set<String> existing = new HashSet<>();
            File[] files = booksDir.listFiles();
            if (files != null) {
                for (File f : files) {
                    if (f.getName().endsWith(".name")) {
                        try {
                            byte[] b = new byte[(int) f.length()];
                            try (FileInputStream in = new FileInputStream(f)) {
                                int r = in.read(b);
                                if (r > 0) existing.add(new String(b, 0, r, "UTF-8"));
                            }
                        } catch (Exception ignored) {}
                    }
                }
            }
            ArrayDeque<String[]> stack = new ArrayDeque<>();
            stack.push(new String[]{DocumentsContract.getTreeDocumentId(treeUri), "0"});
            while (!stack.isEmpty()) {
                String[] cur = stack.pop();
                String docId = cur[0];
                int depth = Integer.parseInt(cur[1]);
                Uri children = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, docId);
                try (Cursor c = getContentResolver().query(children, new String[]{
                        DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                        DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                        DocumentsContract.Document.COLUMN_MIME_TYPE,
                        DocumentsContract.Document.COLUMN_SIZE}, null, null, null)) {
                    if (c == null) continue;
                    while (c.moveToNext()) {
                        String childId = c.getString(0);
                        String name = c.getString(1);
                        String mime = c.getString(2);
                        long size = c.isNull(3) ? -1 : c.getLong(3);
                        if (DocumentsContract.Document.MIME_TYPE_DIR.equals(mime)) {
                            if (depth < 6) stack.push(new String[]{childId, String.valueOf(depth + 1)});
                            continue;
                        }
                        if (name == null) continue;
                        String lower = name.toLowerCase();
                        boolean isBook = lower.endsWith(".pdf") || lower.endsWith(".epub")
                                || "application/pdf".equals(mime)
                                || "application/epub+zip".equals(mime);
                        if (!isBook) continue;
                        total++;
                        String key = childId + "|" + size;
                        if (imported.contains(key) || existing.contains(name)) {
                            imported.add(key);
                            continue;
                        }
                        Uri docUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, childId);
                        JSONObject o = importUri(docUri, false);
                        if (o != null) {
                            added++;
                            imported.add(key);
                            existing.add(name);
                        }
                    }
                } catch (Exception ignored) {}
            }
            prefs().edit().putStringSet("folderImported", imported).apply();
            result.put("name", prefs().getString("folderName", ""));
            result.put("added", added);
            result.put("total", total);
        } catch (Exception e) {
            try { result.put("error", String.valueOf(e.getMessage())); } catch (Exception ignored) {}
        }
        return result;
    }

    private void scanFolderAsync() {
        new Thread(() -> {
            JSONObject r = scanFolder();
            final String json = r.toString();
            runOnUiThread(() -> web.evaluateJavascript(
                    "window.onFolderScanned && window.onFolderScanned(" + JSONObject.quote(json) + ")", null));
        }).start();
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == PICK_FILES) {
            Uri[] result = null;
            if (resultCode == RESULT_OK && data != null) {
                if (data.getClipData() != null) {
                    int n = data.getClipData().getItemCount();
                    result = new Uri[n];
                    for (int i = 0; i < n; i++) {
                        result[i] = data.getClipData().getItemAt(i).getUri();
                    }
                } else if (data.getData() != null) {
                    result = new Uri[]{data.getData()};
                }
            }
            if (fileChooserCallback != null) {
                fileChooserCallback.onReceiveValue(result);
                fileChooserCallback = null;
            }
            return;
        }
        if (requestCode == PICK_FOLDER) {
            if (resultCode != RESULT_OK || data == null || data.getData() == null) return;
            Uri treeUri = data.getData();
            try {
                getContentResolver().takePersistableUriPermission(treeUri,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION);
            } catch (Exception ignored) {}
            prefs().edit()
                    .putString("folderUri", treeUri.toString())
                    .putString("folderName", folderName(treeUri))
                    .apply();
            scanFolderAsync();
            return;
        }
        if (requestCode != PICK || resultCode != RESULT_OK || data == null) return;
        new Thread(() -> {
            JSONArray arr = new JSONArray();
            if (data.getClipData() != null) {
                for (int i = 0; i < data.getClipData().getItemCount(); i++) {
                    JSONObject o = importUri(data.getClipData().getItemAt(i).getUri(), false);
                    if (o != null) arr.put(o);
                }
            } else if (data.getData() != null) {
                JSONObject o = importUri(data.getData(), false);
                if (o != null) arr.put(o);
            }
            final String json = arr.toString();
            runOnUiThread(() -> web.evaluateJavascript(
                    "window.onBooksImported && window.onBooksImported(" + JSONObject.quote(json) + ")", null));
        }).start();
    }

    @Override
    public void onBackPressed() {
        web.evaluateJavascript("window.onAndroidBack ? window.onAndroidBack() : false", value -> {
            if (!"true".equals(value)) finish();
        });
    }

    @Override
    protected void onResume() {
        super.onResume();
        // Returning from the "install unknown apps" settings screen:
        // continue the in-app update install automatically.
        if (pendingApk != null && pendingApk.exists() && canInstallPackages()) {
            File f = pendingApk; pendingApk = null;
            launchInstaller(f);
        }
    }

    private boolean canInstallPackages() {
        return Build.VERSION.SDK_INT < 26
                || getPackageManager().canRequestPackageInstalls();
    }

    private void launchInstaller(File apk) {
        if (!canInstallPackages()) {
            pendingApk = apk;
            web.evaluateJavascript(
                    "window.onInstallPermissionNeeded && window.onInstallPermissionNeeded()", null);
            try {
                Intent i = new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                        Uri.parse("package:" + getPackageName()));
                startActivity(i);
            } catch (Exception e) {
                Toast.makeText(this, "Allow Raff to install apps, then try again",
                        Toast.LENGTH_LONG).show();
            }
            return;
        }
        Uri uri = new Uri.Builder().scheme("content")
                .authority(getPackageName() + ".apkprovider")
                .appendPath(apk.getName()).build();
        Intent i = new Intent(Intent.ACTION_VIEW);
        i.setDataAndType(uri, "application/vnd.android.package-archive");
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION
                | Intent.FLAG_ACTIVITY_NEW_TASK);
        try {
            startActivity(i);
        } catch (Exception e) {
            Toast.makeText(this, "Install failed: " + e.getMessage(),
                    Toast.LENGTH_LONG).show();
        }
    }

    // Serves the downloaded update APK from cache to the system installer.
    public static class ApkProvider extends ContentProvider {
        private File updateFile(String name) throws Exception {
            File dir = new File(getContext().getCacheDir(), "updates");
            File f = new File(dir, name);
            if (!f.getCanonicalPath().startsWith(dir.getCanonicalPath())) return null;
            return f;
        }
        @Override public boolean onCreate() { return true; }
        @Override public Cursor query(Uri uri, String[] p, String sel,
                String[] args, String sort) {
            MatrixCursor c = new MatrixCursor(
                    new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
            try {
                File f = updateFile(uri.getLastPathSegment());
                if (f != null && f.exists()) c.addRow(new Object[]{f.getName(), f.length()});
            } catch (Exception ignored) {}
            return c;
        }
        @Override public String getType(Uri uri) {
            return "application/vnd.android.package-archive";
        }
        @Override public Uri insert(Uri uri, ContentValues v) { return null; }
        @Override public int delete(Uri uri, String sel, String[] args) { return 0; }
        @Override public int update(Uri uri, ContentValues v, String sel,
                String[] args) { return 0; }
        @Override public ParcelFileDescriptor openFile(Uri uri, String mode)
                throws java.io.FileNotFoundException {
            try {
                File f = updateFile(uri.getLastPathSegment());
                if (f == null || !f.exists())
                    throw new java.io.FileNotFoundException(uri.toString());
                return ParcelFileDescriptor.open(f,
                        ParcelFileDescriptor.MODE_READ_ONLY);
            } catch (java.io.FileNotFoundException e) {
                throw e;
            } catch (Exception e) {
                throw new java.io.FileNotFoundException(uri.toString());
            }
        }
    }

    public class Bridge {
        @JavascriptInterface
        public void pickBooks() {
            runOnUiThread(() -> {
                Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
                i.addCategory(Intent.CATEGORY_OPENABLE);
                i.setType("*/*");
                i.putExtra(Intent.EXTRA_MIME_TYPES,
                        new String[]{"application/pdf", "application/epub+zip"});
                i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
                startActivityForResult(i, PICK);
            });
        }

        @JavascriptInterface
        public String listBooks() {
            JSONArray arr = new JSONArray();
            File[] files = booksDir.listFiles();
            if (files != null) {
                for (File f : files) {
                    String n = f.getName();
                    if (!(n.endsWith(".pdf") || n.endsWith(".epub"))) continue;
                    try {
                        String name = n;
                        File side = new File(booksDir, n + ".name");
                        if (side.exists()) {
                            byte[] b = new byte[(int) side.length()];
                            try (FileInputStream in = new FileInputStream(side)) {
                                int read = in.read(b);
                                if (read > 0) name = new String(b, 0, read, "UTF-8");
                            }
                        }
                        JSONObject o = new JSONObject();
                        o.put("id", n);
                        o.put("name", name);
                        o.put("size", f.length());
                        o.put("added", f.lastModified());
                        arr.put(o);
                    } catch (Exception ignored) {}
                }
            }
            return arr.toString();
        }

        @JavascriptInterface
        public boolean deleteBook(String id) {
            try {
                File f = new File(booksDir, id);
                if (!f.getCanonicalPath().startsWith(booksDir.getCanonicalPath())) return false;
                new File(booksDir, id + ".name").delete();
                return f.delete();
            } catch (Exception e) {
                return false;
            }
        }

        @JavascriptInterface
        public void pickFolder() {
            runOnUiThread(() -> {
                Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT_TREE);
                i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION
                        | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
                startActivityForResult(i, PICK_FOLDER);
            });
        }

        @JavascriptInterface
        public String folderInfo() {
            JSONObject o = new JSONObject();
            try {
                String uri = prefs().getString("folderUri", null);
                o.put("hasFolder", uri != null);
                o.put("name", prefs().getString("folderName", ""));
            } catch (Exception ignored) {}
            return o.toString();
        }

        @JavascriptInterface
        public void rescanFolder() {
            scanFolderAsync();
        }

        @JavascriptInterface
        public void removeFolder() {
            String uriStr = prefs().getString("folderUri", null);
            if (uriStr != null) {
                try {
                    getContentResolver().releasePersistableUriPermission(
                            Uri.parse(uriStr), Intent.FLAG_GRANT_READ_URI_PERMISSION);
                } catch (Exception ignored) {}
            }
            prefs().edit().remove("folderUri").remove("folderName")
                    .remove("folderImported").apply();
        }

        @JavascriptInterface
        public String appVersion() {
            try {
                return getPackageManager()
                        .getPackageInfo(getPackageName(), 0).versionName;
            } catch (Exception e) {
                return "0.3.8";
            }
        }

        @JavascriptInterface
        public void openUrl(String url) {
            runOnUiThread(() -> {
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
                } catch (Exception e) {
                    Toast.makeText(MainActivity.this, url, Toast.LENGTH_LONG).show();
                }
            });
        }

        @JavascriptInterface
        public void shareText(String title, String text) {
            runOnUiThread(() -> {
                Intent i = new Intent(Intent.ACTION_SEND);
                i.setType("text/plain");
                i.putExtra(Intent.EXTRA_SUBJECT, title);
                i.putExtra(Intent.EXTRA_TEXT, text);
                startActivity(Intent.createChooser(i, title));
            });
        }

        @JavascriptInterface
        public void copyText(String text) {
            runOnUiThread(() -> {
                ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
                if (cm != null) cm.setPrimaryClip(ClipData.newPlainText("Raff", text));
            });
        }

        // Save a tool output (merged/split/rotated PDF) as a new library book.
        @JavascriptInterface
        public String saveBookBase64(String name, String base64) {
            try {
                String lower = name.toLowerCase();
                String ext = lower.endsWith(".epub") ? ".epub" : ".pdf";
                String id = UUID.randomUUID().toString().replace("-", "") + ext;
                File out = new File(booksDir, id);
                try (FileOutputStream os = new FileOutputStream(out)) {
                    os.write(Base64.decode(base64, Base64.DEFAULT));
                }
                try (FileOutputStream os = new FileOutputStream(new File(booksDir, id + ".name"))) {
                    os.write(name.getBytes("UTF-8"));
                }
                JSONObject o = new JSONObject();
                o.put("id", id); o.put("name", name); o.put("size", out.length());
                return o.toString();
            } catch (Exception e) {
                return "";
            }
        }

        // Digitally sign a prepared PDF (JS added the signature field and
        // placeholders) with a self-signed certificate whose key lives in the
        // Android Keystore and never leaves the phone. Saves the signed copy
        // as a new book; returns its JSON like saveBookBase64, or "".
        @JavascriptInterface
        public String signBookBase64(String name, String base64, String signerName) {
            try {
                String cn = signerName == null || signerName.trim().isEmpty() ? "Raff" : signerName.trim();
                java.security.KeyStore ks = java.security.KeyStore.getInstance("AndroidKeyStore");
                ks.load(null);
                String alias = "raff-signing";
                java.security.cert.X509Certificate cert = null;
                java.security.PrivateKey key = null;
                if (ks.containsAlias(alias)) {
                    cert = (java.security.cert.X509Certificate) ks.getCertificate(alias);
                    key = (java.security.PrivateKey) ks.getKey(alias, null);
                    if (cert == null || !cert.getSubjectX500Principal().getName().contains("CN=" + cn)) {
                        ks.deleteEntry(alias);
                        cert = null; key = null;
                    }
                }
                if (key == null) {
                    java.util.Calendar start = java.util.Calendar.getInstance();
                    java.util.Calendar end = java.util.Calendar.getInstance();
                    end.add(java.util.Calendar.YEAR, 20);
                    android.security.keystore.KeyGenParameterSpec spec =
                            new android.security.keystore.KeyGenParameterSpec.Builder(
                                    alias, android.security.keystore.KeyProperties.PURPOSE_SIGN)
                                    .setDigests(android.security.keystore.KeyProperties.DIGEST_SHA256)
                                    .setSignaturePaddings(android.security.keystore.KeyProperties.SIGNATURE_PADDING_RSA_PKCS1)
                                    .setKeySize(2048)
                                    .setCertificateSubject(new javax.security.auth.x500.X500Principal("CN=" + cn.replace(",", " ")))
                                    .setCertificateSerialNumber(java.math.BigInteger.valueOf(System.currentTimeMillis()))
                                    .setCertificateNotBefore(start.getTime())
                                    .setCertificateNotAfter(end.getTime())
                                    .build();
                    java.security.KeyPairGenerator gen = java.security.KeyPairGenerator.getInstance(
                            android.security.keystore.KeyProperties.KEY_ALGORITHM_RSA, "AndroidKeyStore");
                    gen.initialize(spec);
                    gen.generateKeyPair();
                    cert = (java.security.cert.X509Certificate) ks.getCertificate(alias);
                    key = (java.security.PrivateKey) ks.getKey(alias, null);
                }
                byte[] signed = Signer.sign(Base64.decode(base64, Base64.DEFAULT), key, cert);
                String id = UUID.randomUUID().toString().replace("-", "") + ".pdf";
                File out = new File(booksDir, id);
                try (FileOutputStream os = new FileOutputStream(out)) { os.write(signed); }
                try (FileOutputStream os = new FileOutputStream(new File(booksDir, id + ".name"))) {
                    os.write(name.getBytes("UTF-8"));
                }
                JSONObject o = new JSONObject();
                o.put("id", id); o.put("name", name); o.put("size", out.length());
                return o.toString();
            } catch (Exception e) {
                return "";
            }
        }

        // Save an exported file (text / image / markdown) to Downloads.
        @JavascriptInterface
        public String saveDownloadBase64(String name, String mime, String base64) {
            try {
                byte[] data = Base64.decode(base64, Base64.DEFAULT);
                if (Build.VERSION.SDK_INT >= 29) {
                    ContentValues v = new ContentValues();
                    v.put(MediaStore.Downloads.DISPLAY_NAME, name);
                    v.put(MediaStore.Downloads.MIME_TYPE, mime);
                    v.put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Raff");
                    Uri uri = getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
                    if (uri == null) return "";
                    try (OutputStream os = getContentResolver().openOutputStream(uri)) {
                        if (os == null) return "";
                        os.write(data);
                    }
                    return "Downloads/Raff/" + name;
                } else {
                    File dir = new File(getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), "Raff");
                    if (!dir.exists()) dir.mkdirs();
                    File out = new File(dir, name);
                    try (FileOutputStream os = new FileOutputStream(out)) { os.write(data); }
                    return out.getAbsolutePath();
                }
            } catch (Exception e) {
                return "";
            }
        }

        // Delta (OTA) update: the web layer downloads only changed asset
        // files (usually index.html, ~90 KB) instead of the whole APK.
        @JavascriptInterface
        public String assetHash(String name) {
            try {
                java.security.MessageDigest md = java.security.MessageDigest.getInstance("SHA-256");
                File ota = new File(getFilesDir(), "ota/" + name);
                InputStream in = ota.exists() ? new FileInputStream(ota)
                        : getAssets().open(name);
                byte[] buf = new byte[65536]; int n;
                while ((n = in.read(buf)) > 0) md.update(buf, 0, n);
                in.close();
                StringBuilder sb = new StringBuilder();
                for (byte b : md.digest()) sb.append(String.format("%02x", b));
                return sb.toString();
            } catch (Exception e) { return ""; }
        }

        @JavascriptInterface
        public boolean saveOtaBase64(String name, String base64) {
            try {
                if (name.contains("..")) return false;
                File out = new File(getFilesDir(), "ota/" + name);
                if (!out.getCanonicalPath().startsWith(
                        new File(getFilesDir(), "ota").getCanonicalPath())) return false;
                out.getParentFile().mkdirs();
                try (FileOutputStream os = new FileOutputStream(out)) {
                    os.write(Base64.decode(base64, Base64.DEFAULT));
                }
                return true;
            } catch (Exception e) { return false; }
        }

        @JavascriptInterface
        public void reloadApp() {
            runOnUiThread(() -> {
                File otaIndex = new File(getFilesDir(), "ota/index.html");
                web.loadUrl(otaIndex.exists()
                        ? "file://" + otaIndex.getAbsolutePath()
                        : "file:///android_asset/index.html");
            });
        }

        // In-app update: download the APK inside Raff (with progress),
        // verify SHA-256 when given, then hand it to the system installer.
        // Android still shows its own install confirmation, and the first
        // time it asks to allow Raff to install apps; after returning from
        // that settings screen the install continues automatically.
        @JavascriptInterface
        public void installUpdate(final String url, final String sha256) {
            new Thread(() -> {
                try {
                    File dir = new File(getCacheDir(), "updates");
                    if (!dir.exists()) dir.mkdirs();
                    File out = new File(dir, "raff-update.apk");
                    java.net.HttpURLConnection conn =
                            (java.net.HttpURLConnection) new java.net.URL(url).openConnection();
                    conn.setInstanceFollowRedirects(true);
                    conn.setConnectTimeout(30000);
                    conn.setReadTimeout(60000);
                    long total = conn.getContentLengthLong();
                    java.security.MessageDigest md =
                            java.security.MessageDigest.getInstance("SHA-256");
                    try (InputStream in = conn.getInputStream();
                         OutputStream os = new FileOutputStream(out)) {
                        byte[] buf = new byte[65536]; int n; long done = 0; int lastPct = -1;
                        while ((n = in.read(buf)) > 0) {
                            os.write(buf, 0, n);
                            md.update(buf, 0, n);
                            done += n;
                            if (total > 0) {
                                int pct = (int) (done * 100 / total);
                                if (pct != lastPct) {
                                    lastPct = pct;
                                    final int p = pct;
                                    runOnUiThread(() -> web.evaluateJavascript(
                                            "window.onUpdateProgress && window.onUpdateProgress(" + p + ")", null));
                                }
                            }
                        }
                    }
                    if (sha256 != null && !sha256.isEmpty()) {
                        StringBuilder sb = new StringBuilder();
                        for (byte b : md.digest()) sb.append(String.format("%02x", b));
                        if (!sb.toString().equalsIgnoreCase(sha256)) {
                            out.delete();
                            throw new Exception("hash mismatch");
                        }
                    }
                    runOnUiThread(() -> launchInstaller(out));
                } catch (Exception e) {
                    runOnUiThread(() -> web.evaluateJavascript(
                            "window.onUpdateFailed && window.onUpdateFailed()", null));
                }
            }).start();
        }

        @JavascriptInterface
        public void toast(String msg) {
            runOnUiThread(() -> Toast.makeText(MainActivity.this, msg, Toast.LENGTH_SHORT).show());
        }
    }
}
