# cspell:ignore BAAB maxrss getloadavg sysconf getaffinity rustc codegen
"""Measure the saved valueFlowExclude comparison with fresh Linux processes."""
import argparse
import csv
import datetime
import hashlib
import json
import os
import pathlib
import platform
import re
import subprocess
import tempfile
import time


def digest(path):
    with pathlib.Path(path).open('rb') as source:
        return hashlib.file_digest(source, 'sha256').hexdigest()


def tree_digest(root):
    result = hashlib.sha256()
    for path in sorted(p for p in root.rglob('*') if p.is_file() and '.git' not in p.parts):
        result.update(str(path.relative_to(root)).encode() + b'\0' + path.read_bytes())
    return result.hexdigest()


def input_inventory(root):
    files = {}
    for path in sorted(p for p in root.rglob('*') if p.is_file() and '.git' not in p.parts):
        content = path.read_bytes()
        files[str(path.relative_to(root))] = {
            'bytes': len(content), 'lines': content.count(b'\n'), 'sha256': hashlib.sha256(content).hexdigest(),
        }
    return files


def full_revision(value, label):
    if not re.fullmatch(r'[0-9a-f]{40}', value):
        raise ValueError(f'{label} must be a full lowercase hexadecimal revision')
    return value


def exact_keys(value, expected, label):
    if not isinstance(value, dict) or set(value) != set(expected):
        raise ValueError(f'{label} must contain exactly: {", ".join(sorted(expected))}')


def non_empty_string(value, label):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f'{label} must be a non-empty string')


def validate_build_entry(entry, label):
    exact_keys(entry, ['sourceRevision', 'binarySha256', 'builtAt', 'host', 'rustc', 'cargo', 'command', 'profile'], label)
    for key in ['sourceRevision', 'binarySha256', 'builtAt', 'rustc', 'cargo', 'command']:
        non_empty_string(entry[key], f'{label}.{key}')
    if not re.fullmatch(r'[0-9a-f]{64}', entry['binarySha256']):
        raise ValueError(f'{label}.binarySha256 must be lowercase hexadecimal SHA-256')
    if not re.fullmatch(r'\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z', entry['builtAt']):
        raise ValueError(f'{label}.builtAt must be an exact UTC timestamp')
    try:
        datetime.datetime.strptime(entry['builtAt'], '%Y-%m-%dT%H:%M:%SZ')
    except ValueError as error:
        raise ValueError(f'{label}.builtAt must be an exact UTC timestamp') from error
    exact_keys(entry['host'], ['platform', 'cpuModel'], f'{label}.host')
    non_empty_string(entry['host']['platform'], f'{label}.host.platform')
    non_empty_string(entry['host']['cpuModel'], f'{label}.host.cpuModel')
    exact_keys(entry['profile'], ['lto', 'codegenUnits', 'strip', 'incremental'], f'{label}.profile')
    if type(entry['profile']['lto']) is not bool:
        raise ValueError(f'{label}.profile.lto must be a boolean')
    if type(entry['profile']['codegenUnits']) is not int or entry['profile']['codegenUnits'] < 1:
        raise ValueError(f'{label}.profile.codegenUnits must be a positive integer')
    non_empty_string(entry['profile']['strip'], f'{label}.profile.strip')
    if type(entry['profile']['incremental']) is not bool:
        raise ValueError(f'{label}.profile.incremental must be a boolean')


def load_build_metadata(path, revisions, binary_hashes):
    metadata = json.loads(path.read_text())
    exact_keys(metadata, ['schemaVersion', 'baseline', 'candidate'], 'build metadata')
    if type(metadata['schemaVersion']) is not int or metadata['schemaVersion'] != 1:
        raise ValueError('build metadata schemaVersion must be 1')
    builds = {}
    for arm, label in [('A', 'baseline'), ('B', 'candidate')]:
        entry = metadata[label]
        validate_build_entry(entry, f'build metadata {label}')
        if entry['sourceRevision'] != revisions[arm]:
            raise ValueError(f'build metadata {label}.sourceRevision does not match the {label} revision argument')
        if entry['binarySha256'] != binary_hashes[arm]:
            raise ValueError(f'build metadata {label}.binarySha256 does not match the {label} executable')
        builds[arm] = entry
    return builds


def host_tool_version(tool):
    try:
        return subprocess.check_output([tool, '--version'], text=True).strip()
    except (OSError, subprocess.CalledProcessError) as error:
        raise RuntimeError(f'required measurement-host provenance command failed: {tool} --version') from error


def measurement_host(environment):
    cpu_model = next((line.split(':', 1)[1].strip() for line in pathlib.Path('/proc/cpuinfo').read_text().splitlines()
                      if line.startswith('model name')), 'unknown')
    return {
        'platform': platform.platform(),
        'cpuModel': cpu_model,
        'physicalMemoryBytes': os.sysconf('SC_PAGE_SIZE') * os.sysconf('SC_PHYS_PAGES'),
        'affinity': sorted(os.sched_getaffinity(0)),
        'xdgRuntimeDir': environment.get('XDG_RUNTIME_DIR'),
        'rustc': host_tool_version('rustc'),
        'cargo': host_tool_version('cargo'),
    }


def command(binary, config, corpus):
    return [str(binary), 'check', '--jobs', '1', '--root', str(corpus), '--config',
            str(corpus / config), '--format', 'json']


def invoke(binary, config, env, corpus):
    with tempfile.TemporaryFile() as stdout_file, tempfile.TemporaryFile() as stderr_file:
        started = time.perf_counter()
        process = subprocess.Popen(command(binary, config, corpus), stdout=stdout_file,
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


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('corpus', type=pathlib.Path)
parser.add_argument('baseline_binary', type=pathlib.Path)
parser.add_argument('candidate_binary', type=pathlib.Path)
parser.add_argument('output_prefix', type=pathlib.Path)
parser.add_argument('baseline_revision')
parser.add_argument('candidate_revision')
parser.add_argument('dependency_lockfile', type=pathlib.Path)
parser.add_argument('build_metadata', type=pathlib.Path)
arguments = parser.parse_args()
corpus = arguments.corpus.resolve()
binaries = {'A': arguments.baseline_binary.resolve(), 'B': arguments.candidate_binary.resolve()}
prefix = arguments.output_prefix.resolve()
revisions = {
    'A': full_revision(arguments.baseline_revision, 'baseline revision'),
    'B': full_revision(arguments.candidate_revision, 'candidate revision'),
}
dependency_lockfile = arguments.dependency_lockfile.resolve()
cells = [
    ('control-flow', 'flow.yml', 'flow.yml'),
    ('opt-in-exclude', 'flow.yml', 'skip.yml'),
]

csv_path = pathlib.Path(str(prefix) + '.csv')
provenance_path = pathlib.Path(str(prefix) + '-provenance.json')
if csv_path.exists() or provenance_path.exists():
    raise FileExistsError(f'refusing to overwrite prior cohort: {prefix}')
binary_hashes = {arm: digest(path) for arm, path in binaries.items()}
assert len(set(binary_hashes.values())) == 2, 'baseline and candidate binaries must differ'
build_metadata = load_build_metadata(arguments.build_metadata.resolve(), revisions, binary_hashes)
input_digest = tree_digest(corpus)
input_files = input_inventory(corpus)
environment = os.environ.copy()
environment.pop('RAYON_NUM_THREADS', None)
static_provenance = {
    'corpusSha256': input_digest,
    'inputFiles': input_files,
    'materializeSha256': digest(pathlib.Path(__file__).with_name('materialize.py')),
    'measureSha256': digest(__file__),
    'configsSha256': {name: digest(corpus / name) for name in ['flow.yml', 'skip.yml']},
    'dependencyLockSha256': digest(dependency_lockfile),
    'measurementHost': measurement_host(environment),
}
baseline_exclude_check = invoke(binaries['A'], 'skip.yml', environment, corpus)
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
        warm = invoke(binaries[arm], configs[arm], environment, corpus)
        validate(warm, configs[arm])
    for block, order in enumerate(['ABBA', 'BAAB', 'ABBA', 'BAAB']):
        for position, arm in enumerate(order):
            result = invoke(binaries[arm], configs[arm], environment, corpus)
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
provenance = {
    'provenanceVersion': 2,
    'baselineRevision': revisions['A'],
    'candidateRevision': revisions['B'],
    'binaryHashes': binary_hashes,
    'binaries': {arm: str(path) for arm, path in binaries.items()},
    'builds': build_metadata,
    **static_provenance,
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
