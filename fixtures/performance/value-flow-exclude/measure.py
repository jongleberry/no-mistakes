# cspell:ignore BAAB maxrss getloadavg sysconf getaffinity rustc codegen
"""Measure the saved valueFlowExclude comparison with fresh Linux processes."""
import csv
import hashlib
import json
import os
import pathlib
import platform
import subprocess
import sys
import tempfile
import time

corpus = pathlib.Path(sys.argv[1]).resolve()
binaries = {'A': pathlib.Path(sys.argv[2]).resolve(), 'B': pathlib.Path(sys.argv[3]).resolve()}
prefix = pathlib.Path(sys.argv[4]).resolve()
revisions = {'A': sys.argv[5], 'B': sys.argv[6]}
dependency_lockfile = pathlib.Path(sys.argv[7]).resolve()
cells = [
    ('control-flow', 'flow.yml', 'flow.yml'),
    ('opt-in-exclude', 'flow.yml', 'skip.yml'),
]


def digest(path):
    with pathlib.Path(path).open('rb') as source:
        return hashlib.file_digest(source, 'sha256').hexdigest()


def tree_digest(root):
    result = hashlib.sha256()
    for path in sorted(p for p in root.rglob('*') if p.is_file() and '.git' not in p.parts):
        result.update(str(path.relative_to(root)).encode() + b'\0' + path.read_bytes())
    return result.hexdigest()


def command(binary, config):
    return [str(binary), 'check', '--jobs', '1', '--root', str(corpus), '--config',
            str(corpus / config), '--format', 'json']


def invoke(binary, config, env):
    with tempfile.TemporaryFile() as stdout_file, tempfile.TemporaryFile() as stderr_file:
        started = time.perf_counter()
        process = subprocess.Popen(command(binary, config), stdout=stdout_file,
                                   stderr=stderr_file, env=env)
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = os.waitstatus_to_exitcode(status)
        wall = time.perf_counter() - started
        stdout_file.seek(0)
        stderr_file.seek(0)
        stdout = stdout_file.read()
        stderr = stderr_file.read()
    return dict(wall=wall, user=usage.ru_utime, system=usage.ru_stime,
                rss=usage.ru_maxrss, exit=process.returncode,
                stdout=stdout, stderr=stderr)


def validate(result, config):
    report = json.loads(result['stdout'])
    for key in ['advisories', 'codebase', 'integration', 'queues', 'react', 'rules']:
        assert not report.get(key), (config, key, report.get(key))
    if config == 'flow.yml':
        assert result['exit'] == 0, result['exit']
        assert not report.get('warnings'), report.get('warnings')
        assert not report.get('incomplete'), report.get('incomplete')
    else:
        assert result['exit'] == 1, result['exit']
        assert len(report.get('incomplete', [])) == 1, report.get('incomplete')
        assert len(report.get('warnings', [])) == 1, report.get('warnings')
        incomplete_file = report['incomplete'][0]['file']
        assert incomplete_file == 'src/vendor.min.js' or incomplete_file.endswith('/src/vendor.min.js'), report['incomplete']


csv_path = prefix.with_suffix('.csv')
provenance_path = pathlib.Path(str(prefix) + '-provenance.json')
if csv_path.exists() or provenance_path.exists():
    raise FileExistsError(f'refusing to overwrite prior cohort: {prefix}')
binary_hashes = {arm: digest(path) for arm, path in binaries.items()}
assert len(set(binary_hashes.values())) == 2, 'baseline and candidate binaries must differ'
input_digest = tree_digest(corpus)
input_files = {}
for path in sorted(p for p in corpus.rglob('*') if p.is_file() and '.git' not in p.parts):
    content = path.read_bytes()
    input_files[str(path.relative_to(corpus))] = {
        'bytes': len(content), 'lines': content.count(b'\n'), 'sha256': hashlib.sha256(content).hexdigest(),
    }
environment = os.environ.copy()
environment.pop('RAYON_NUM_THREADS', None)
baseline_exclude_check = invoke(binaries['A'], 'skip.yml', environment)
assert baseline_exclude_check['exit'] != 0, 'baseline unexpectedly accepts valueFlowExclude'
assert b'unknown field' in baseline_exclude_check['stderr'], baseline_exclude_check['stderr']
baseline_exclude_validation = {
    'exit': baseline_exclude_check['exit'],
    'stdoutSha256': hashlib.sha256(baseline_exclude_check['stdout']).hexdigest(),
    'stderrSha256': hashlib.sha256(baseline_exclude_check['stderr']).hexdigest(),
}
rows = []
for cell, config_a, config_b in cells:
    configs = {'A': config_a, 'B': config_b}
    for arm in 'AB':
        warm = invoke(binaries[arm], configs[arm], environment)
        validate(warm, configs[arm])
    for block, order in enumerate(['ABBA', 'BAAB', 'ABBA', 'BAAB']):
        for position, arm in enumerate(order):
            result = invoke(binaries[arm], configs[arm], environment)
            validate(result, configs[arm])
            rows.append(dict(cell=cell, block=block, position=position, arm=arm,
                             revision=revisions[arm], binarySha256=binary_hashes[arm],
                             config=configs[arm], wallSeconds=result['wall'],
                             userCpuSeconds=result['user'], systemCpuSeconds=result['system'],
                             peakRssKiB=result['rss'], exit=result['exit'],
                             stdoutSha256=hashlib.sha256(result['stdout']).hexdigest(),
                             stderrSha256=hashlib.sha256(result['stderr']).hexdigest(),
                             load1=os.getloadavg()[0]))
    for arm in 'AB':
        arm_rows = [row for row in rows if row['cell'] == cell and row['arm'] == arm]
        assert len({row['stdoutSha256'] for row in arm_rows}) == 1, (cell, arm, 'stdout')
        assert len({row['stderrSha256'] for row in arm_rows}) == 1, (cell, arm, 'stderr')
        assert len({row['exit'] for row in arm_rows}) == 1, (cell, arm, 'exit')
    cell_rows = [row for row in rows if row['cell'] == cell]
    output_pairs = {(row['arm'], row['stdoutSha256'], row['exit']) for row in cell_rows}
    if cell == 'control-flow':
        assert len({(stdout, status) for _, stdout, status in output_pairs}) == 1
    else:
        assert len({(stdout, status) for _, stdout, status in output_pairs}) == 2
    print(json.dumps({'cell': cell, 'samples': len(cell_rows)}), flush=True)

assert tree_digest(corpus) == input_digest, 'input corpus changed while sampling'
assert {arm: digest(path) for arm, path in binaries.items()} == binary_hashes
with csv_path.open('w', newline='') as output:
    writer = csv.DictWriter(output, fieldnames=list(rows[0]))
    writer.writeheader()
    writer.writerows(rows)
cpu_model = next((line.split(':', 1)[1].strip() for line in pathlib.Path('/proc/cpuinfo').read_text().splitlines()
                  if line.startswith('model name')), 'unknown')
provenance = {
    'baselineRevision': revisions['A'],
    'candidateRevision': revisions['B'],
    'binaryHashes': binary_hashes,
    'binaries': {arm: str(path) for arm, path in binaries.items()},
    'corpusSha256': input_digest,
    'inputFiles': input_files,
    'materializeSha256': digest(pathlib.Path(__file__).with_name('materialize.py')),
    'measureSha256': digest(__file__),
    'configsSha256': {name: digest(corpus / name) for name in ['flow.yml', 'skip.yml']},
    'dependencyLockSha256': digest(dependency_lockfile),
    'platform': platform.platform(),
    'cpuModel': cpu_model,
    'physicalMemoryBytes': os.sysconf('SC_PAGE_SIZE') * os.sysconf('SC_PHYS_PAGES'),
    'affinity': sorted(os.sched_getaffinity(0)),
    'xdgRuntimeDir': environment.get('XDG_RUNTIME_DIR'),
    'rustc': subprocess.check_output(['rustc', '--version'], text=True).strip(),
    'cargo': subprocess.check_output(['cargo', '--version'], text=True).strip(),
    'buildCommand': 'CARGO_BUILD_JOBS=8 TMPDIR=/var/tmp cargo build --locked --release -p no-mistakes',
    'buildProfile': {'lto': True, 'codegenUnits': 1, 'strip': 'symbols', 'incremental': False},
    'commandShape': 'no-mistakes check --jobs 1 --root <corpus> --config <corpus>/<config> --format json',
    'observer': 'off',
    'jobs': 1,
    'warmupsPerArmPerCell': 1,
    'baselineExcludeValidation': baseline_exclude_validation,
    'ordersPerCell': ['ABBA', 'BAAB', 'ABBA', 'BAAB'],
    'samplesPerArmPerCell': 8,
    'cells': [{'cell': cell, 'baselineConfig': a, 'candidateConfig': b} for cell, a, b in cells],
}
provenance_path.write_text(json.dumps(provenance, indent=2) + '\n')
print(json.dumps({'csv': str(csv_path), 'provenance': str(provenance_path), 'samples': len(rows)}))
