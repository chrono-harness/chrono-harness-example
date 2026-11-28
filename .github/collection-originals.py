"""Exercise the installed pair query, collect two real units and check retained contributions."""
import copy, hashlib, json, os, platform, shutil, subprocess, sys
from pathlib import Path

stage=Path(sys.argv[1]).resolve()
root,=stage.glob('full-public-*/integration')
state=root/'.chrono-harness/state'
bins=root/'.chrono-harness/bin'
runner=bins/'chrono-harness'
project=bins/'chrono-judge-projects'
def packed(value): return json.dumps(value,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode()
def digest(raw): return hashlib.sha256(raw).hexdigest()
def read(path): return json.loads(path.read_bytes())
def evidence(cmd,payload=None):
    return subprocess.run(cmd,cwd=root,env=env,input=None if payload is None else packed(payload)+b"\n",capture_output=True,timeout=300)
def success(cmd,payload=None):
    proc=evidence(cmd,payload)
    assert proc.returncode==0,(cmd,proc.returncode,proc.stdout[-600:],proc.stderr[-1000:])
    return proc.stdout
def project_query(op,payload): return evidence([project,op],payload)
def acknowledged(proc):
    assert proc.returncode==0 and not proc.stdout.strip(),(proc.returncode,proc.stderr[-750:],proc.stdout[-300:])
def rejected(proc,text):
    assert proc.returncode==2 and text in proc.stderr.decode(),(text,proc.returncode,proc.stderr[-1050:],proc.stdout[-120:])
    return proc.stderr.decode().strip()
def project_finding(req,expected):
    result=json.loads(success([project,'evaluate-projects-v1'],dict(request=req)))
    assert result['status']=='fail' and len(result['findings'])==1 and result['findings'][0]['message']==expected,(expected,result['findings'])
    return expected

report=read(state/'report.json')
env={k:v for k,v in os.environ.items() if k not in ('GH_TOKEN','GITHUB_TOKEN','SSH_AUTH_SOCK')}
env.update(report['environment']['effective'])
if runner.is_symlink():
    tmp=bins/'chrono-harness-qualification-copy'
    shutil.copy2(runner.resolve(strict=True),tmp)
    assert digest(tmp.read_bytes())==report['request']['runner']['sha256']
    tmp.replace(runner)
catalog=read(root/'.chrono-harness/projects.json')
impact=report['impact']
reached=set(impact['closure']['reached'])|set(report['tests']['selected'])
owners=sorted({d['identity'] for key in reached for d in impact['nodes'].get(key,{}).get('candidate_definitions',[]) if d['identity'].startswith(('project:','script:'))})
assert owners
acknowledged(project_query('check-pairs-v1',dict(registry=catalog,owners=owners)))
changed=copy.deepcopy(catalog)
production=next(row for row in changed['scripts'] if row.get('test_script') and 'script:'+row['id'] in owners)
production['language']='rust' if production['language']!='rust' else 'python'
acknowledged(project_query('check-pairs-v1',dict(registry=changed,owners=[])))
pair_diagnostic=rejected(project_query('check-pairs-v1',dict(registry=changed,owners=owners)),'E_TEST_LANGUAGE: script:'+production['id'])

units=report['request']['observations']['execution_units']
collection_file=root/units['report_path']
if not collection_file.is_file():
    for unit in sorted(units['units']):
        success([runner,'check','--unit',unit])
    success([runner,'check','--collect'])
full=read(root/units['report_path'])
judges={j['id']:j for j in full['judges']}
assert full['candidate']==report['candidate'] and judges['projects']['process']['sha256']==digest(project.read_bytes())
assert judges['projects']['response']['status'] in ('pass','warn') and judges['workflow']['response']['status'] in ('warn','pass')
platform_name='macos-aarch64' if platform.system()=='Darwin' else 'linux-x86_64'
bindings=read(root/'.chrono-harness/full'/('judges-'+platform_name+'.json'))['judges']
def request_for(name):
    v=json.loads(success([runner,'judge-evidence-v1'],dict(operation='retained-judges', request=full['request'], bindings=bindings, records=full['judges'],judge=name)))
    return v['Ok']['request']
req=request_for('projects')
wf=request_for('workflow')
projects=judges['projects']['response']['outputs'];routes=judges['routes']['response']['outputs']
results=projects['tests'];completion=results['completion'];required=completion['required_units']
assert completion==projects['collected_completion'] and completion['status']=='passed' and required==['example','harness']
manifest=root/completion['source'];raw=manifest.read_bytes();assert digest(raw)==completion['source_sha256']
source=json.loads(raw);unit=source['reports'][0]['unit'];unit_path=root/source['reports'][0]['path'];unit_raw=unit_path.read_bytes();assert digest(unit_raw)==source['reports'][0]['sha256']
replay=dict(request=wf,effective_inputs=full['effective_inputs'],plan=routes['execution_plan'],results=results,retained=None)
retained={**replay,'retained':dict(request=wf,artifacts=full['artifacts'])}
acknowledged(project_query('check-collection-v1',replay))
acknowledged(project_query('check-collection-v1',retained))

def replay_failure(query, label, expected):
    output=project_query('check-collection-v1',query)
    assert output.stdout==b'',(label,output.stdout)
    actual=rejected(output,expected)
    return {'exit':output.returncode,'stderr':actual}

live={}
try:
    for label, change, wanted in [
        ('unknown unit',lambda m: m['reports'][0].update(unit='unknown-unit'),
         'E_COLLECTION_INPUT: unknown or duplicate unit report'),
        ('duplicate unit',lambda m: m['reports'].append(m['reports'][0]),
         'E_COLLECTION_INPUT: unknown or duplicate unit report'),
        ('absent required unit',lambda m: m['reports'].pop(),
         'E_COLLECTION_INPUT: missing required unit report'),
    ]:
        trial=copy.deepcopy(source)
        change(trial)
        manifest.write_bytes(packed(trial))
        live[label]=project_finding(req,wanted)
finally:
    manifest.write_bytes(raw)
restored=json.loads(success([project,'evaluate-projects-v1'],dict(request=req)))
assert restored['status']==judges['projects']['response']['status']
assert restored['outputs']['collected_completion']==completion
errors={}
reason='E_COLLECTION_INPUT: completed original coverage/tools differ'
for field,value in [('warnings',[{'unit':unit,'finding':{'level':'warning','code':'W_TEST','message':'extra'}}]),
                    ('removal_sources',{'test:unknown':[unit]}),
                    ('required_units',required[:-1]),
                    ('tests',{}),
                    ('tools',{})]:
    query=copy.deepcopy(retained)
    target=query['results'] if field=='tests' else query['results']['completion']
    assert target[field]!=value
    target[field]=value
    errors[field]=replay_failure(query,field,reason)
first=completion['reports'][0]
wrong=state/'import-projects-108-original.json'
with wrong.open('xb') as f:
    f.write((root/first['retained_path']).read_bytes())
try:
    query=copy.deepcopy(replay)
    query['results']['completion']['reports'][0]['retained_path']=str(wrong.relative_to(root))
    errors['address']=replay_failure(query,'address','E_COLLECTION_INPUT: original source bytes/address')
finally:
    wrong.unlink()
acknowledged(project_query('check-collection-v1',replay))
acknowledged(project_query('check-collection-v1',retained))
print('PROJECT_QUERY '+json.dumps(dict(candidate=full['candidate'],binary=digest(project.read_bytes()),
      pair_owners=owners,pair_diagnostic=pair_diagnostic,units=required,manifest=completion['source_sha256'],
      original_digests=[r['sha256'] for r in completion['reports']],live=live,replay=errors,recovered=True),
      sort_keys=True),flush=True)
