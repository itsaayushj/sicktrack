#!/usr/bin/env bash
set -euo pipefail
pid=${1:-$(pgrep -n -x sicktrack || true)}
[[ "$pid" =~ ^[0-9]+$ ]] || { echo 'Usage: benchmark-linux.sh MAIN_PID (or launch installed sicktrack first)'; exit 1; }
python3 - "$pid" <<'PY'
import sys,time,os
from pathlib import Path
root=int(sys.argv[1]); hz=os.sysconf('SC_CLK_TCK')
def sample():
 rows={}
 for p in Path('/proc').glob('[0-9]*'):
  try:
   a=(p/'stat').read_text().rsplit(')',1)[1].split(); rows[int(p.name)]=(int(a[1]),int(a[11])+int(a[12]))
  except (OSError,ValueError,IndexError): pass
 ids={root}
 while True:
  more={i for i,(parent,_) in rows.items() if parent in ids}-ids
  if not more: break
  ids.update(more)
 rss=pss=0; missing=0
 for i in ids:
  try:
   d=dict((x.split(':')[0],x.split(':')[1].strip()) for x in Path(f'/proc/{i}/smaps_rollup').read_text().splitlines() if ':' in x);rss+=int(d['Rss'].split()[0]);pss+=int(d['Pss'].split()[0])
  except (OSError,KeyError,ValueError): missing+=1
 return {i:rows[i][1] for i in ids if i in rows},rss,pss,missing
if not Path(f'/proc/{root}').exists():sys.exit('PID not found')
a,_,_,_=sample();start=time.monotonic();time.sleep(5);b,r,p,m=sample();cpu=sum(max(0,b[i]-a[i]) for i in a.keys()&b.keys())/hz/(time.monotonic()-start)*100
print(f'Processes: {len(b)} | RSS: {r/1024:.1f} MiB | PSS: {p/1024:.1f} MiB | CPU: {cpu:.2f}% of one core (5s sample) | unreadable memory records: {m}')
PY
