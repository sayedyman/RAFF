package online.sayedportfolio.raff;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.cert.X509Certificate;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;

/**
 * PDF digital signature (adbe.pkcs7.detached): fills the /ByteRange and
 * /Contents placeholders the JS side prepared with pdf-lib, with a CMS
 * SignedData over everything except the Contents hex string itself.
 * Pure Java (no Android APIs) so it can be verified on a desktop JVM
 * against pdfsig/openssl.
 */
public final class Signer {
    private Signer() {}

    /** Sign a prepared PDF in place; returns the signed bytes. */
    public static byte[] sign(byte[] pdf, PrivateKey key, X509Certificate cert) throws Exception {
        String text = new String(pdf, StandardCharsets.ISO_8859_1);
        int contentsAt = text.indexOf("/Contents <");
        if (contentsAt < 0) throw new IllegalArgumentException("no signature placeholder");
        int hexStart = contentsAt + "/Contents <".length();
        int hexEnd = text.indexOf('>', hexStart);
        if (hexEnd < 0) throw new IllegalArgumentException("unterminated signature placeholder");
        int capacity = (hexEnd - hexStart) / 2;

        int rangeAt = text.indexOf("/ByteRange [");
        if (rangeAt < 0) throw new IllegalArgumentException("no ByteRange placeholder");
        int numbersAt = rangeAt + "/ByteRange [".length();
        int numbersEnd = text.indexOf(']', numbersAt);
        // Fixed-width numbers were reserved by the preparer; keep the width.
        String reserved = text.substring(numbersAt, numbersEnd);
        int[] range = {0, hexStart - 1, hexEnd + 1, pdf.length - (hexEnd + 1)};
        StringBuilder filled = new StringBuilder();
        for (int i = 0; i < range.length; i++) {
            if (i > 0) filled.append(' ');
            filled.append(range[i]);
        }
        if (filled.length() > reserved.length()) throw new IllegalArgumentException("ByteRange placeholder too small");
        while (filled.length() < reserved.length()) filled.append(' ');
        byte[] out = pdf.clone();
        byte[] rangeBytes = filled.toString().getBytes(StandardCharsets.US_ASCII);
        System.arraycopy(rangeBytes, 0, out, numbersAt, rangeBytes.length);

        MessageDigest md = MessageDigest.getInstance("SHA-256");
        md.update(out, range[0], range[1]);
        md.update(out, range[2], range[3]);
        byte[] digest = md.digest();

        byte[] cms = cmsSignedData(key, cert, digest);
        if (cms.length > capacity) throw new IllegalArgumentException("signature larger than placeholder");
        StringBuilder hex = new StringBuilder(capacity * 2);
        for (byte b : cms) hex.append(String.format(Locale.US, "%02x", b));
        while (hex.length() < capacity * 2) hex.append('0');
        byte[] hexBytes = hex.toString().getBytes(StandardCharsets.US_ASCII);
        System.arraycopy(hexBytes, 0, out, hexStart, hexBytes.length);
        return out;
    }

    private static byte[] cmsSignedData(PrivateKey key, X509Certificate cert, byte[] digest) throws Exception {
        byte[] sha256 = seq(oid(2, 16, 840, 1, 101, 3, 4, 2, 1), nul());
        byte[] rsa = seq(oid(1, 2, 840, 113549, 1, 1, 1), nul());
        byte[] dataOid = oid(1, 2, 840, 113549, 1, 7, 1);
        byte[] signedDataOid = oid(1, 2, 840, 113549, 1, 7, 2);

        SimpleDateFormat fmt = new SimpleDateFormat("yyMMddHHmmss'Z'", Locale.US);
        fmt.setTimeZone(TimeZone.getTimeZone("UTC"));
        List<byte[]> attrs = new ArrayList<>();
        attrs.add(seq(oid(1, 2, 840, 113549, 1, 9, 3), set(dataOid)));
        attrs.add(seq(oid(1, 2, 840, 113549, 1, 9, 5),
                set(tlv(0x17, fmt.format(new Date()).getBytes(StandardCharsets.US_ASCII)))));
        attrs.add(seq(oid(1, 2, 840, 113549, 1, 9, 4), set(octet(digest))));
        attrs.sort((a, b) -> {
            int n = Math.min(a.length, b.length);
            for (int i = 0; i < n; i++) {
                int d = (a[i] & 0xFF) - (b[i] & 0xFF);
                if (d != 0) return d;
            }
            return a.length - b.length;
        });
        byte[] attrsBody = concat(attrs.toArray(new byte[0][]));

        Signature signer = Signature.getInstance("SHA256withRSA");
        signer.initSign(key);
        signer.update(tlv(0x31, attrsBody)); // signedAttrs signed as SET OF
        byte[] signature = signer.sign();

        byte[] issuerAndSerial = seq(cert.getIssuerX500Principal().getEncoded(),
                tlv(0x02, cert.getSerialNumber().toByteArray()));
        byte[] signerInfo = seq(
                tlv(0x02, new byte[]{1}),
                issuerAndSerial,
                sha256,
                tlv(0xA0, attrsBody),
                rsa,
                octet(signature));
        byte[] signedData = seq(
                tlv(0x02, new byte[]{1}),
                set(sha256),
                seq(dataOid),
                tlv(0xA0, cert.getEncoded()),
                set(signerInfo));
        return seq(signedDataOid, tlv(0xA0, signedData));
    }

    private static byte[] concat(byte[]... parts) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (byte[] p : parts) out.write(p, 0, p.length);
        return out.toByteArray();
    }

    private static byte[] tlv(int tag, byte[] body) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(tag);
        if (body.length < 128) {
            out.write(body.length);
        } else if (body.length < 256) {
            out.write(0x81); out.write(body.length);
        } else if (body.length < 65536) {
            out.write(0x82); out.write(body.length >> 8); out.write(body.length);
        } else {
            out.write(0x83); out.write(body.length >> 16); out.write(body.length >> 8); out.write(body.length);
        }
        out.write(body, 0, body.length);
        return out.toByteArray();
    }

    private static byte[] seq(byte[]... parts) { return tlv(0x30, concat(parts)); }
    private static byte[] set(byte[]... parts) { return tlv(0x31, concat(parts)); }
    private static byte[] octet(byte[] body) { return tlv(0x04, body); }
    private static byte[] nul() { return new byte[]{0x05, 0x00}; }

    private static byte[] oid(int... arcs) {
        ByteArrayOutputStream body = new ByteArrayOutputStream();
        body.write(arcs[0] * 40 + arcs[1]);
        for (int i = 2; i < arcs.length; i++) {
            int v = arcs[i];
            int[] stack = new int[5];
            int n = 0;
            stack[n++] = v & 0x7F;
            v >>>= 7;
            while (v != 0) { stack[n++] = 0x80 | (v & 0x7F); v >>>= 7; }
            for (int j = n - 1; j >= 0; j--) body.write(stack[j]);
        }
        return tlv(0x06, body.toByteArray());
    }
}
