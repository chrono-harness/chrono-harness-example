"""Replay the old and Rust-backed public Python API with the same command boundaries."""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
import tomllib
from types import ModuleType, SimpleNamespace

original, candidate, destination = map(Path,sys.argv[1:])
ROOT = Path.cwd()
FIXED = 'a' * 40
PATHS = ['.chrono-harness/install-tools.sh','.chrono-harness/installer/mise.toml','.chrono-harness/installer/request.json',
         '.config/mise/conf.d/.gitignore','.config/mise/conf.d/selected-chrono-harness.toml','.github/dependabot.yml',
         '.github/workflows/dependabot-auto-merge.yml','.github/roadmap.cjs','.github/PULL_REQUEST_TEMPLATE.md',
         *[f'.github/ISSUE_TEMPLATE/{name}.yml' for name in ('bug','documentation','enhancement','question')],
         'docs/licenses/methodology-attribution.md','docs/licenses/trureturing-Apache-2.0.txt',
         '.github/workflows/issue-roadmap.yml','.config/mise/conf.d/chrono-harness.toml']
MANIFEST=PATHS[-1]
def run(root,case):
    root=root.resolve()
    out=io.StringIO()
    calls=[]
    error=None
    with tempfile.TemporaryDirectory() as scratch, contextlib.redirect_stdout(out):
        render=Path(scratch)
        norm=lambda t:str(t).replace(scratch,'<render>').replace(str(root),'<checkout>')
        def copy(source,target,**kw):
            calls.append(['copy',source,norm(target),kw])
            for name in PATHS:
                f=target/name
                f.parent.mkdir(parents=True,exist_ok=True)
                f.write_bytes((root/name).read_bytes())
            (target/'AGENTS.md').symlink_to('CLAUDE.md' if case!='guide' else 'other')
            if case=='file': (target/PATHS[3]).write_bytes(b'other')
            if case=='pins': (target/PATHS[-2]).write_bytes(b'nopins')
            if case=='retention': (target/'.chrono-harness/maintain-checks.json').touch()
        answers=dict(_src_path='gh:chrono-harness/chrono-harness-copier',_commit='v1.2.3',repository='example/host',
                     local_check_retention=case=='local-retention',native_check_keep_seconds=0)
        if case=='wrongtag': answers['_commit']='dev'
        if case=='wrongsource': answers['_src_path']='mirror'
        sys.modules['copier']=ModuleType('copier');sys.modules['copier'].run_copy=copy
        sys.modules['yaml']=ModuleType('yaml');sys.modules['yaml'].safe_load=lambda _:answers
        sys.modules.pop('host_decisions',None)
        spec=importlib.util.spec_from_file_location('verify_template',root/'.github/verify-template.py')
        m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
        def git(args,**kw):
            calls.append(['git',args,kw])
            return {'badgit':'only','badref':FIXED+' refs/heads/main','badoid':'bad '+args[-1]}.get(case,FIXED+' '+args[-1])
        def cmd(args,**kw):
            env=kw['env']
            calls.append(['run',args,norm(kw['cwd']),{k:norm(v) for k,v in sorted(env.items()) if k in ('MISE_DISABLE_TOOLS','MISE_TRUSTED_CONFIG_PATHS','CHRONO_CI_FIXED_PINS','CHRONO_TOOL_CHANNEL')}, kw.get('input'),kw.get('text'),kw.get('capture_output'),kw.get('check')])
            receipt=render/'.chrono-harness/state/tool-selection/versions.toml';receipt.parent.mkdir(parents=True,exist_ok=True)
            version=tomllib.loads((root/MANIFEST).read_text())['tools']['http:chrono-diagnostics']['version']
            if args[0]=='sh':
                if env.get('CHRONO_CI_FIXED_PINS','').endswith('invalid-checksums.toml') and 'CHRONO_TOOL_CHANNEL' not in env:
                    if case=='clobber': receipt.write_text('changed')
                    return SimpleNamespace(returncode=0 if case=='accepted' else 5,stderr='other' if case=='wrong-error' else 'SHA-256 mismatch for chrono-diagnostics')
                receipt.write_text('chrono-diagnostics = '+json.dumps([version])+'\n')
                return SimpleNamespace(returncode=0)
            if '--version' in args:
                return SimpleNamespace(stdout='chrono-diagnostics '+('wrong' if case=='wrong-version' else version)+'\n')
            return SimpleNamespace(stdout='"ready"\n"flush"\n{"finished":[]}\n' if case!='bad-trace' else 'other\n')
        m.subprocess=SimpleNamespace(run=cmd,check_output=git)
        os.chdir(root)
        try:
            if case.startswith('normalize-'):
                pins=[FIXED, 'b'*40] if case=='normalize-two' else ([FIXED,FIXED] if case=='normalize-one' else [])
                binary=b'\n'.join(('        uses: chrono-harness/chrono-harness-host-release@'+p).encode() for p in pins)
                print(repr(m.normalize_release_verifier(binary)))
            else:
                m.verify(render);m.install_diagnostics(render)
        except Exception as exc:
            error=[type(exc).__name__,norm(exc)]
        finally: os.chdir(ROOT)
        effects={}
        for fname in ['invalid-checksums.toml','.chrono-harness/state/tool-selection/versions.toml']:
            if (render/fname).is_file(): effects[fname]=(render/fname).read_text()
        return dict(stdout=norm(out.getvalue()), error=error,calls=calls,files=effects)
cases=['success','wrongsource','wrongtag','badgit','badref','badoid','guide','file','pins','retention','local-retention','accepted','wrong-error','clobber','bad-trace','wrong-version','normalize-two','normalize-one','normalize-none']
data={}
for case in cases:
 a=run(original,case);b=run(candidate,case)
 data[case]={'original':a,'candidate':b,'passed':a==b}
destination.write_text(json.dumps(data,indent=2,sort_keys=True))
failed=[k for k,v in data.items() if not v['passed']]
print(sys.version.split()[0],len(cases)-len(failed),'/',len(cases),failed)
assert data['success']['original']['error'] is None
if failed:sys.exit(1)
