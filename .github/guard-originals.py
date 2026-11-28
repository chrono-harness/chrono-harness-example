from pathlib import Path
import json, os, platform, subprocess as sp, sys, hashlib
def git(where,rev):
    return sp.check_output(['git','rev-parse',rev],cwd=where,text=True).strip()
def write(path,doc):
    path.write_text(json.dumps(doc,indent=2)+'\n')

def exercise_guard(binary,where,folder,profile='.chrono-harness/config.json'):
    base=git(where,'HEAD^1');head=git(where,'HEAD');e=dict(os.environ)
    cfg=json.loads((where/profile).read_bytes())
    effective=profile
    if 'platforms' in cfg:
        names=cfg['platforms'];platform_name='macos-aarch64' if platform.system()=='Darwin' else 'linux-x86_64'
        effective=names[platform_name]
        cfg=json.loads((where/effective).read_bytes())
    assert 'guard' not in cfg['facts_git']
    ops=[{'op':'registry-snapshot','endpoint':'base'},{'op':'registry-snapshot','endpoint':'candidate'},{'op':'checked-out-snapshot','endpoint':'candidate'},{'op':'checked-out-snapshot','endpoint':'base'},{'op':'observation'}]
    request=''.join(json.dumps(r)+'\n' for r in [dict(mode='config',config=profile,base=base,candidate=head),*ops]).encode()
    proc=sp.run([binary,'git-facts-v1'],cwd=where,env=e,input=request,capture_output=True,timeout=180)
    for channel in ('stdout','stderr'):(folder/('guard-snapshot.'+channel)).write_bytes(getattr(proc,channel))
    (folder/'guard-snapshot.exit').write_text(str(proc.returncode));proc.check_returncode()
    rows=[json.loads(line) for line in proc.stdout.splitlines()];assert len(rows)==6 and rows[0]=={'Ok':{'bound':True}},rows[0]
    result=[]
    for name,row,oid in zip(['base','candidate','checkout'],rows[1:4],[base,head,head]):
        data=row['Ok'];assert data['effective_path']==effective and data['values'].keys()==data['originals'].keys()
        for path,original in data['originals'].items():
            actual=sp.check_output(['git','show',oid+':'+path],cwd=where,env=e)
            assert actual==original.encode() and json.loads(actual)==data['values'][path]
        result.append(dict(endpoint=name,commit=oid,paths=list(data['originals'])))
    assert rows[2]==rows[3]
    failure=rows[4]['Err']
    if rows[1]['Ok']['originals'][effective]!=rows[2]['Ok']['originals'][effective]:
        prefix='E_GIT_FACTS: '
        assert failure.startswith(prefix)
        error=json.loads(failure[len(prefix):])
        assert error['message']=='Git facts config differs from fixed candidate' and error['observation']['schema']=='chrono-git-facts/v2'
        rejection=error['message']
    else:
        assert failure=='E_SNAPSHOT_IDENTITY: capture requires the explicit checked-out commit'
        rejection=failure
    observation=rows[5]['Ok']
    assert observation['schema']=='chrono-git-facts/v2' and 'inputs' not in observation and observation['processes']
    result=dict(asset=hashlib.sha256(binary.read_bytes()).hexdigest(),input_observation_present='inputs' in observation,config=effective,guard_declared=False,bound=rows[0]['Ok']['bound'],originals=result,mismatched_checkout=rejection)
    write(folder/'guard-snapshot.json',result);return result

if __name__=='__main__':
    where,folder=map(Path,sys.argv[1:3]);binary=(where/'.chrono-harness/bin/chrono-harness').resolve(strict=True)
    receipt=exercise_guard(binary,where,folder)
    print('GUARD_ORIGINALS '+json.dumps(receipt),flush=True)
