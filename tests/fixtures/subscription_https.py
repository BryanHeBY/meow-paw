"""Opt-in fixture. A fresh private CA and IP-SAN leaf; owned loopback only."""
import os
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import time

ROOT = Path(sys.argv[1])
UNTRUSTED_ONLY = sys.argv[2:] == ["untrusted-only"]
assert not sys.argv[2:] or UNTRUSTED_ONLY
YAML = b"proxies: [{name: Fixture, type: direct}]\n"


def openssl(*args):
    subprocess.run(["openssl", *args], cwd=ROOT, check=True, timeout=6,
                   env={**os.environ, "OPENSSL_CONF": str(ROOT / "ca.cnf")},
                   stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)


# Ignore all host OpenSSL configuration and avoid system CA modifications.
(ROOT / "ca.cnf").write_text(
    "[req]\nprompt=no\ndistinguished_name=dn\nx509_extensions=ca\n"
    "[dn]\nCN=Paw fixture private CA\n"
    "[ca]\nbasicConstraints=critical,CA:TRUE\n"
    "keyUsage=critical,keyCertSign,cRLSign\nsubjectKeyIdentifier=hash\n", encoding="ascii"
)
(ROOT / "leaf.cnf").write_text(
    "[req]\nprompt=no\ndistinguished_name=dn\n[dn]\nCN=127.0.0.1\n"
    "[leaf]\nbasicConstraints=critical,CA:FALSE\n"
    "keyUsage=critical,digitalSignature,keyEncipherment\n"
    "extendedKeyUsage=serverAuth\nsubjectAltName=IP:127.0.0.1\n"
    "subjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid:always\n", encoding="ascii"
)
openssl("req", "-new", "-newkey", "rsa:2048", "-nodes", "-x509", "-days", "1",
        "-config", "ca.cnf", "-keyout", "ca.key", "-out", "ca.pem")
openssl("req", "-new", "-newkey", "rsa:2048", "-nodes",
        "-config", "leaf.cnf", "-keyout", "leaf.key", "-out", "leaf.csr")
openssl("x509", "-req", "-in", "leaf.csr", "-CA", "ca.pem", "-CAkey", "ca.key",
        "-set_serial", "1", "-days", "1", "-extfile", "leaf.cnf", "-extensions", "leaf",
        "-out", "leaf.pem")

ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
ctx.load_cert_chain(ROOT / "leaf.pem", ROOT / "leaf.key")
def listen():
    listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    listener.bind(("127.0.0.1", 0))
    listener.listen(4)
    listener.settimeout(5)
    return listener


with listen() as tls_listener, listen() as plain_listener:
    (ROOT / "port.tmp").write_text(str(tls_listener.getsockname()[1]), encoding="ascii")
    (ROOT / "port.tmp").replace(ROOT / "port")
    paths = []
    rejected = 0
    for _ in range(1 if UNTRUSTED_ONLY else 3):
        raw, _ = tls_listener.accept()
        with raw:
            raw.settimeout(3)
            try:
                conn = ctx.wrap_socket(raw, server_side=True)
            except ssl.SSLError:
                rejected += 1
                continue
            with conn:
                request = bytearray()
                while not request.endswith(b"\r\n\r\n") and len(request) < 8192:
                    chunk = conn.recv(1)
                    if not chunk:
                        break
                    request.extend(chunk)
                line = request.split(b"\r\n", 1)[0]
                if line == b"GET /profile?token=fixture-only-marker HTTP/1.1":
                    paths.append("profile")
                    conn.sendall(
                        b"HTTP/1.1 200 OK\r\nProfile-Update-Interval: 2\r\nConnection: close\r\n"
                        + f"Content-Length: {len(YAML)}\r\n\r\n".encode("ascii")
                        + YAML
                    )
                elif line == b"GET /redirect?token=fixture-only-marker HTTP/1.1":
                    paths.append("redirect")
                    conn.sendall(
                        b"HTTP/1.1 302 Found\r\nContent-Length: 0\r\nConnection: close\r\n"
                        + f"Location: http://127.0.0.1:{plain_listener.getsockname()[1]}/plain\r\n\r\n".encode("ascii")
                    )
                else:
                    raise ValueError("unexpected fixture request")
    if UNTRUSTED_ONLY:
        assert rejected == 1 and not paths, "application unexpectedly authenticated the private CA"
        (ROOT / "untrusted-handoff").write_text("1", encoding="ascii")
        sys.exit(0)
    deadline = time.monotonic() + 5
    while not (ROOT / "done").exists() and time.monotonic() < deadline:
        time.sleep(0.025)
    assert (ROOT / "done").exists(), "client did not finish"
    if rejected != 1 or paths != ["profile", "redirect"]:
        raise RuntimeError(f"unexpected handshake/HTTPS path sequence: {rejected}, {paths}")
    plain_listener.setblocking(False)
    try:
        conn, _ = plain_listener.accept()
    except BlockingIOError:
        (ROOT / "plain-accepts").write_text("0", encoding="ascii")
    else:
        conn.close()
        raise RuntimeError("plaintext listener received a connection")
