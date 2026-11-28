"""Run the installed projects judge against a fixed example registry and repairs."""
from copy import deepcopy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

seed = Path(sys.argv[1]).resolve()
output = Path(sys.argv[2]).resolve()
platform = sys.argv[3]
bins = seed / '.chrono-harness/bin'
env = {k: os.environ[k] for k in ('HOME','PATH','TMPDIR','LANG','RUSTUP_HOME','RUSTUP_TOOLCHAIN') if k in os.environ}
env['PATH'] = str(bins) + os.pathsep + env['PATH']
registry = json.loads((seed / '.chrono-harness/projects.json').read_bytes())
assert registry['schema_version'] == 2
rows = {row['id']: i for i, row in enumerate(registry['scripts'])}
example = rows['example']
assert registry['scripts'][example]['tests_for'] == 'message'
assert registry['scripts'][example]['assertion_helpers'] == {'test:example': ['example.check']}
assert registry['scripts'][rows['harness']]['assertion_helpers'] == {'test:harness': ['installer.check-location']}
observations = {}

def run(name, value, expected_exit, diagnostic=''):
    request = {'registry': value, 'owners': ['script:message', 'script:installer']}
    input_bytes = json.dumps(request).encode()
    result = subprocess.run([bins / 'chrono-judge-projects', 'check-pairs-v1'], cwd=seed, env=env,
                            input=input_bytes, capture_output=True, timeout=60)
    fields = dict(exit=result.returncode, stdout=result.stdout.decode(), stderr=result.stderr.decode(),
                  request_sha256=hashlib.sha256(input_bytes).hexdigest())
    observations[name] = fields
    output.write_text(json.dumps(summary, indent=2) + '\n')
    assert result.returncode == expected_exit and diagnostic in fields['stderr'], (name, fields)
    if not expected_exit:
        assert not fields['stderr'], (name, fields)

summary = dict(candidate=subprocess.check_output(['git','rev-parse','HEAD'], cwd=seed, env=env, text=True).strip(),
               platform=platform, judge_sha256=hashlib.sha256((bins/'chrono-judge-registration').read_bytes()).hexdigest(),
               projects_sha256=hashlib.sha256((bins/'chrono-judge-projects').read_bytes()).hexdigest(),
               operation='check-pairs-v1', observations=observations)
run('normal', registry, 0)
value = deepcopy(registry)
row = value['scripts'][example]
original_language = row.pop('language')
row['test_script'] = 'harness'
row['assertion_helpers'] = {'test:harness': []}
run('language_first', value, 2, 'missing field language')
row['language'] = original_language
run('pair_second', value, 2, 'E_TEST_PAIR: script:example requires exactly one of test_script or tests_for')
del row['test_script']
run('owner_before_list', value, 2, 'E_TEST_BINDING: test:harness is not a dedicated test of script:example')
row['assertion_helpers'] = {'test:example': []}
run('empty', value, 2, 'assertion_helpers: empty operation list for test:example')
row['assertion_helpers'] = {'test:example': ['example.check', 'example.check', None]}
run('duplicate_before_invalid', value, 2, 'duplicate ID example.check')
row['assertion_helpers'] = {'test:example': ['example.check', None]}
run('invalid_name', value, 2, 'expected nonempty string')
row['assertion_helpers'] = deepcopy(registry['scripts'][example]['assertion_helpers'])
assert value == registry
run('restored', registry, 0)

legacy = deepcopy(registry)
legacy['schema_version'] = 1
for collection in ('projects', 'scripts'):
    for entry in legacy[collection]:
        entry.pop('language', None)
        entry.pop('assertion_helpers', None)
run('legacy', legacy, 0)
legacy_row = legacy['scripts'][example]
legacy_row['assertion_helpers'] = deepcopy(registry['scripts'][example]['assertion_helpers'])
run('legacy_rejects_helpers', legacy, 2, 'assertion_helpers requires a schema v2 dedicated test')
del legacy_row['assertion_helpers']
run('legacy_restored', legacy, 0)
