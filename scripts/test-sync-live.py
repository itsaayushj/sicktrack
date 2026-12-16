import os
import sys
import json
import uuid
import urllib.request
from datetime import date
from nacl.bindings import (
    crypto_aead_xchacha20poly1305_ietf_encrypt as enc,
    crypto_aead_xchacha20poly1305_ietf_decrypt as dec,
)

key = bytes.fromhex(os.environ["SICKTRACK_SYNC_KEY"])
base = sys.argv[1].rstrip("/")
task_id = str(uuid.uuid4())

change = {
    "collection": "tasks",
    "record_id": task_id,
    "payload": {
        "id": task_id,
        "date": date.today().isoformat(),
        "name": "LAN SYNC TEST - DELETE ME",
        "done": False,
        "pomos": 0,
        "estimateMin": 25
    },
    "version": 1,
    "device_id": "test-phone"
}

nonce = os.urandom(24)
aad = b"sicktrack/v1/push/request"
data = json.dumps({"changes": [change]}).encode()

body = json.dumps({
    "nonce": nonce.hex(),
    "ciphertext": enc(data, aad, nonce, key).hex()
}).encode()

req = urllib.request.Request(
    base + "/sync/v1/push",
    body,
    {"Content-Type": "application/json"}
)

with urllib.request.urlopen(req, timeout=10) as r:
    envelope = json.load(r)

result = json.loads(dec(
    bytes.fromhex(envelope["ciphertext"]),
    b"sicktrack/v1/push/response" + nonce.hex().encode(),
    bytes.fromhex(envelope["nonce"]),
    key
))

print("Task ID:", task_id)
print("Server response:", result)
