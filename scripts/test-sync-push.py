# Run only against SICKTRACK_SYNC_SANDBOX=1. Synthetic records only.
import os, sys, json, urllib.request, urllib.error, uuid
from nacl.bindings import crypto_aead_xchacha20poly1305_ietf_encrypt as enc, crypto_aead_xchacha20poly1305_ietf_decrypt as dec
key=bytes.fromhex(os.environ['SICKTRACK_SYNC_KEY'])
base=sys.argv[1].rstrip('/')
def request(kind, data):
    nonce=os.urandom(24)
    aad=f'sicktrack/v1/{kind}/request'.encode()
    body=json.dumps({'nonce':nonce.hex(),'ciphertext':enc(json.dumps(data).encode(),aad,nonce,key).hex()}).encode()
    return urllib.request.Request(base+'/sync/v1/'+kind,body,{'Content-Type':'application/json'}),nonce

def send(kind, pair, expected=200):
    req,nonce=pair
    try:
        with urllib.request.urlopen(req,timeout=10) as r: e=json.load(r)
    except urllib.error.HTTPError as e:
        if e.code!=expected: raise
        return None
    assert expected==200, 'Expected rejection'
    return json.loads(dec(bytes.fromhex(e['ciphertext']),f'sicktrack/v1/{kind}/response'.encode()+nonce.hex().encode(),bytes.fromhex(e['nonce']),key))

id='sandbox-'+uuid.uuid4().hex
c={'collection':'tasks','record_id':id,'payload':{'id':id,'name':'Synthetic test'},'version':1,'device_id':'test-phone'}
def push(*changes): return request('push',{'changes':changes})
p=push(c)
assert send('push',p)['applied']==1
print('Create: PASS')
send('push',p,409)
print('Replay: PASS')
assert send('push',push(c))['applied']==0
print('Duplicate: PASS')
new=dict(c,version=2,payload={'id':id,'name':'Edited'})
bad=dict(c,record_id='invalid')
send('push',push(new,bad),400)
assert send('push',push(new))['applied']==1
print('Atomic rollback and edit: PASS')
assert send('push',push(c))['applied']==0
print('Outdated edit: PASS')
assert send('push',push(dict(c,version=3,payload=None)))['applied']==1
print('Deletion: PASS')
page=send('pull',request('pull',{'after':0}))
while True:
    matches=[e['change'] for e in page['entries'] if e['change']['record_id']==id]
    if not page['more']: break
    page=send('pull',request('pull',{'after':page['next']}))
assert matches and matches[-1]['payload'] is None
print('Pull tombstone: PASS')
