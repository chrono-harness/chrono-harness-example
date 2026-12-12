import json,os,subprocess,tempfile,sys
from pathlib import Path
area=Path.cwd()
if len(sys.argv) > 1:
 area=Path(sys.argv[1]).resolve()
legacy=area/'archive-baseline/.chrono-harness/ci/archive-context.py'
candidate=area/'example-archive/.chrono-harness/ci/archive-context.py'
base='a'*40
good=dict(schema_version=2,operation='validate.delta',base=base,candidate='b'*40,dev_tip=base)
cases=[('ready',json.dumps(good),'file'),('raw whitespace',json.dumps(good,indent=2)+'\n','file'),('no FULL_CONTEXT',None,'file'),('empty','', 'file'),('non-object','[]','file'),('missing schema','{}','file'),('schema',json.dumps(dict(good,schema_version=3)),'file'),('operation',json.dumps(dict(good,operation='other')),'file'),('bad base type',json.dumps(dict(good,base=7)),'file'),('bad base',json.dumps(dict(good,base='A'*40)),'file'),('bad candidate',json.dumps(dict(good,candidate='A'*40)),'file'),('different tip',json.dumps(dict(good,dev_tip='b'*40)),'file'),('no output variable',json.dumps(good),None),('output directory',json.dumps(good),'directory')]
cases.extend([
 ('context directory',json.dumps(good),'context-directory'),
 ('output parent missing',json.dumps(good),'missing-parent'),
 ('output is context',json.dumps(good),'same-file'),
 ('missing operation','{"schema_version":2}','file'),
 ('missing base',json.dumps({k:v for k,v in good.items() if k!='base'}),'file'),
 ('missing candidate',json.dumps({k:v for k,v in good.items() if k!='candidate'}),'file'),
 ('missing tip',json.dumps({k:v for k,v in good.items() if k!='dev_tip'}),'file'),
 ('bad candidate type',json.dumps(dict(good,candidate=[])),'file'),
 ('invalid input bytes',b'\xff','file'),
 ('escaped surrogate',json.dumps(dict(good,base=chr(0xd800))),'file'),
 ('BOM and extra literal',chr(0xfeff)+json.dumps(dict(good,unknown=float("nan"))),'file'),
 ('sixty-four digits',json.dumps(dict(good,candidate='e'*64)),'file'),
 ('multiple failures',json.dumps(dict(good,base='A',candidate=[],dev_tip=False)),'file'),
])
if Path('/dev/full').exists():
 cases.extend([('output flush failure',json.dumps(good),'full'),('context write failure',json.dumps(good),'full-context')])
observed=[]
with tempfile.TemporaryDirectory(dir=area) as runroot:
 root=Path(runroot)
 for name,raw,kind in cases:
  result=[]
  for script,files in [(legacy,legacy.parent),(candidate,candidate.parent)]:
   import shutil
   ci=root/'cmd/.chrono-harness/ci'
   ci.mkdir(parents=True,exist_ok=True)
   for rel in ['host_decisions.py','installer_storage.rs']:
    shutil.copy2(files/rel, ci/rel)
   shutil.copy2(script,ci/'archive-context.py')
   seeds=ci/'archive-context'
   if not seeds.exists():seeds.symlink_to(candidate.parent/'archive-context')
   entry=[sys.executable,str(ci/'archive-context.py')]
   ctx=root/'context.json'
   if ctx.is_symlink() or ctx.is_file():ctx.unlink()
   if ctx.is_dir():ctx.rmdir()
   if kind=='context-directory':ctx.mkdir()
   elif kind=='full-context':ctx.symlink_to('/dev/full')
   else:ctx.write_bytes(b'prior')
   output=root/'output'
   if output.is_file():output.unlink()
   if output.is_dir():output.rmdir()
   if kind=='directory':output.mkdir()
   elif kind=='file':output.write_bytes(b'previous\n')
   env={'PATH':os.environ['PATH'],'PYTHONDONTWRITEBYTECODE':'1'}
   if kind is not None:env['GITHUB_OUTPUT']={'missing-parent':'absent/out','same-file':'context.json','full':'/dev/full'}.get(kind,'output')
   if raw is not None:env['FULL_CONTEXT']=raw
   p=subprocess.run(entry,cwd=root,env=env,capture_output=True)
   result.append(dict(status=p.returncode,stdout=p.stdout.decode(),stderr=p.stderr.decode(),context=ctx.read_bytes().hex() if ctx.is_file() else 'directory' if ctx.is_dir() else 'device',output=output.read_bytes().hex() if output.is_file() else None))
  diffs=[k for k in result[0] if result[0][k]!=result[1][k]]
  observed.append(dict(name=name,differences=diffs,original=result[0],rust=result[1]))
  print(name,diffs)
(area/('archive-public-boundaries-'+str(sys.version_info.minor)+'.json')).write_text(json.dumps(observed,indent=2)+'\n')
if any(row['differences'] for row in observed):sys.exit(1)
