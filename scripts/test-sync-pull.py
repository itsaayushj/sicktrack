# Requires PyNaCl. Read-only test; never prints the key or study contents.
import os, json, urllib.request, sys
from nacl.bindings import crypto_aead_xchacha20poly1305_ietf_encrypt as enc, crypto_aead_xchacha20poly1305_ietf_decrypt as dec
key=bytes.fromhex(os.environ['SICKTRACK_SYNC_KEY'])
url=sys.argv[1].rstrip('/')+'/sync/v1/pull'
after=0
while True:
    nonce=os.urandom(24)
    body=json.dumps({'nonce':nonce.hex(),'ciphertext':enc(json.dumps({'after':after}).encode(),b'sicktrack/v1/pull/request',nonce,key).hex()}).encode()
    req=urllib.request.Request(url,body,{'Content-Type':'application/json'})
    with urllib.request.urlopen(req,timeout=10) as r: e=json.load(r)
    page=json.loads(dec(bytes.fromhex(e['ciphertext']),b'sicktrack/v1/pull/response'+nonce.hex().encode(),bytes.fromhex(e['nonce']),key))
    print('Records:',len(page['entries']),'next:',page['next'],'more:',page['more'])
    if not page['more']: break
    assert page['next']>after
    after=page['next']
