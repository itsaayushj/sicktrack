import os
import sys
import json
import urllib.request
import urllib.error
from pathlib import Path
from nacl.bindings import (
    crypto_aead_xchacha20poly1305_ietf_encrypt as enc,
    crypto_aead_xchacha20poly1305_ietf_decrypt as dec,
)

base = sys.argv[1].rstrip("/")
invite = Path.home() / ".local/share/com.sicktrack.desktop/pairing-invite"
key = bytes.fromhex(invite.read_text().strip())

def send(kind, data, key, device_id=None):
    nonce = os.urandom(24)
    aad = f"sicktrack/v1/{kind}/request".encode()

    envelope = {
        "nonce": nonce.hex(),
        "ciphertext": enc(
            json.dumps(data).encode(), aad, nonce, key
        ).hex()
    }

    if device_id:
        envelope["device_id"] = device_id

    req = urllib.request.Request(
        base + "/sync/v1/" + kind,
        json.dumps(envelope).encode(),
        {"Content-Type": "application/json"}
    )

    with urllib.request.urlopen(req, timeout=10) as r:
        response = json.load(r)

    return json.loads(dec(
        bytes.fromhex(response["ciphertext"]),
        f"sicktrack/v1/{kind}/response".encode()
        + nonce.hex().encode(),
        bytes.fromhex(response["nonce"]),
        key
    ))

result = send("pair", {
    "action": "request",
    "name": "SICKTRACK Test Phone"
}, key)

assert result["status"] == "pending"
print("Pairing request: PASS")

result = send("pair", {"action": "claim"}, key)
assert result["status"] == "pending"
print("Approval required: PASS")

input("Approve pairing from the desktop tray, then press Enter...")

result = send("pair", {"action": "claim"}, key)
assert result["status"] == "approved"

device_id = result["device_id"]
device_key = bytes.fromhex(result["key"])
assert len(device_key) == 32

print("Encrypted credential delivery: PASS")
print("Device ID:", device_id)

page = send("pull", {"after": 0}, device_key, device_id)
print("Device authentication: PASS")
print("Records received:", len(page["entries"]))

try:
    send("pair", {"action": "claim"}, key)
    raise AssertionError("Invitation was reused")
except urllib.error.HTTPError as e:
    assert e.code == 401
    print("Single-use invitation: PASS")

try:
    send("pull", {"after": 0}, os.urandom(32), device_id)
    raise AssertionError("Incorrect key accepted")
except urllib.error.HTTPError as e:
    assert e.code == 401
    print("Incorrect credential rejection: PASS")

print("ALL PAIRING TESTS PASSED")
