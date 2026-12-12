import argparse, json, os, re, runpy, subprocess, sys
from pathlib import Path
root=Path(sys.argv[1]).resolve(); dest=Path(sys.argv[2])
ci=root/'.chrono-harness/ci'
m=runpy.run_path(str(ci/'host_decisions.py'))
results={}
def record(name,func):
 try: results[name]=['return',func()]
 except BaseException as error: results[name]=['exception',type(error).__name__,error.args]
for k in ['WHITESPACE','BUSINESS_CASES','TRIM_CHARS','SOURCE']:
 record(k,lambda k=k:str(m[k]) if k=='SOURCE' else m[k])
for k in ['host_projection','adoption_projection','admission_projection','adoption_examples','absent','']:
 record('projection:'+k,lambda k=k:m['projection'](k))
for k in ['adoption','admission','absent',25]:
 record('rules:'+str(k),lambda k=k:m['rules'](k))
for i,(rule,value,expected) in enumerate(json.loads(m['projection']('adoption_examples'))):
 record('case'+str(i),lambda:m['require']('adoption',rule,value,'invalid '+rule))
for rule,value,expected in [('ref',{},{}),('ref',True,1),('usage',1,None),('usage',0,None),('local-retention',0,None),('tag','v１.２.３',None),('tag',b'v1.2.3',None),('commit','a'*40,None),('missing',None,None),('file',b'\xff',b'\xfe'),('source',None,None)]:
 record(str((rule,value)),lambda:m['require']('adoption',rule,value,'error',expected))
for f in ['projection','rules']:
 record(f+'-cache',lambda f=f:list(m[f].cache_info()))
 record(f+'-identity',lambda f=f:(m[f]('adoption' if f=='rules' else 'adoption_examples') is m[f]('adoption' if f=='rules' else 'adoption_examples')))
 record(f+'-cache-clear',lambda f=f:m[f].cache_clear())
for i,args in enumerate([[],['--unknown'],['--adopted-executable','yes','yes','0.2','linux'],['--adopted-executable','no','yes','0.2','linux'],['--adopted-executable','no'],['--adopted-executable','a','b','c','d','e']]):
 proc=subprocess.run([sys.executable,'-B',str(ci/'host_decisions.py'),*args],capture_output=True)
 results['cli'+str(i)]=[proc.returncode,proc.stdout.decode(),proc.stderr.decode().replace(str(root),'<root>')]
for p in ['message.py','check.py']:
 proc=subprocess.run([sys.executable,'-B',p],cwd=root,capture_output=True)
 results[p]=[proc.returncode,proc.stdout.decode(),proc.stderr.decode().replace(str(root),'<root>')]
results['SOURCE'][1]=results['SOURCE'][1].replace(str(root),'<root>')
dest.write_text(json.dumps(results,indent=2,ensure_ascii=True))
