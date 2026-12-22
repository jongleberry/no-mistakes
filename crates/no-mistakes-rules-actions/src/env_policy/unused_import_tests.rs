use super::*;
use tests::*;

#[test]
fn tracked_scripts_with_package_or_local_imports_are_unseen_readers() {
    let deploy = workflow("AWS_REGION", "node scripts/deploy.mjs");
    for source in [
        "import { S3Client } from '@aws-sdk/client-s3';\nconsole.log(new S3Client({}));",
        "export { x } from '@aws-sdk/client-s3';",
        "const s3 = require('@aws-sdk/client-s3');",
        "const s3 = await import('@aws-sdk/client-s3');",
        "import { read } from './helper.mjs';\nread();",
        "import { read } from '../lib/helper.mjs';\nread();",
    ] {
        let files = MemoryFiles([("scripts/deploy.mjs", source)].into());
        let result = unused_result(&deploy, files);
        assert_eq!((result.0, result.1), (0, 1), "{source}: {result:?}");
    }
}

#[test]
fn tracked_scripts_with_only_builtin_imports_stay_visible() {
    let build = workflow("UNUSED", "node scripts/build.mjs");
    for source in [
        "import fs from 'node:fs';\nimport path from 'path';\nconsole.log(fs.existsSync(path.join('a', 'b')));",
        "const os = require('node:os');\nconsole.log(os.platform());",
    ] {
        let files = MemoryFiles([("scripts/build.mjs", source)].into());
        let result = unused_result(&build, files);
        assert_eq!((result.0, result.1), (1, 0), "{source}: {result:?}");
    }
    for (path, source) in [
        (
            "scripts/build.ts",
            "import type { Stats } from 'node:fs';\nconsole.log('ok');",
        ),
        (
            "scripts/build.ts",
            "import type { Helper } from './types';\nconsole.log('ok');",
        ),
    ] {
        let files = MemoryFiles([(path, source)].into());
        let result = unused_result(&workflow("UNUSED", &format!("node {path}")), files);
        assert_eq!(
            (result.0, result.1),
            (1, 0),
            "{source}: type-only imports stay visible"
        );
    }
    let reads = workflow("USED", "node scripts/build.mjs");
    let files = MemoryFiles(
        [(
            "scripts/build.mjs",
            "import fs from 'node:fs';\nconsole.log(process.env.USED);",
        )]
        .into(),
    );
    assert_eq!(unused_result(&reads, files).0, 0);
}

#[test]
fn tracked_scripts_spawning_processes_are_unseen_readers() {
    let deploy = workflow("AWS_REGION", "node scripts/deploy.mjs");
    for source in [
        "import { execSync } from 'node:child_process';\nexecSync('deploy');",
        "const { Worker } = require('worker_threads');\nnew Worker('./w.js');",
        "import cluster from 'node:cluster';\nconsole.log(cluster.isPrimary);",
    ] {
        let files = MemoryFiles([("scripts/deploy.mjs", source)].into());
        let result = unused_result(&deploy, files);
        assert_eq!((result.0, result.1), (0, 1), "{source}: {result:?}");
    }
}

#[test]
fn python_imports_and_process_spawns_are_unseen_readers() {
    let deploy = workflow("AWS_REGION", "python scripts/deploy.py");
    for source in [
        "import boto3\nprint(boto3.client('s3'))",
        "from boto3 import client\nprint(client('s3'))",
        "import helper\nhelper.run()",
        "import subprocess\nsubprocess.run(['deploy'])",
        "import multiprocessing\nprint(multiprocessing.cpu_count())",
        "import os\nos.system('deploy')",
        "import os\nos.execv('/bin/deploy', [])",
        "import os\nos.spawnlp(os.P_WAIT, 'deploy')",
        "import os\nos.popen('deploy')",
        "import runpy\nrunpy.run_module('deploy')",
        "import importlib\nimportlib.import_module('deploy')",
        "import ctypes\nprint(ctypes.CDLL('x'))",
        "import asyncio\nasyncio.create_subprocess_exec('echo')",
        "import asyncio\nasyncio.create_subprocess_shell('echo')",
        "from asyncio import create_subprocess_exec\ncreate_subprocess_exec('echo')",
        "import asyncio as aio\naio.create_subprocess_shell('echo')",
        "import pty\npty.spawn(['echo'])",
        "from pty import spawn\nspawn(['echo'])",
    ] {
        let files = MemoryFiles([("scripts/deploy.py", source)].into());
        let result = unused_result(&deploy, files);
        assert_eq!((result.0, result.1), (0, 1), "{source}: {result:?}");
    }
}

#[test]
fn python_stdlib_imports_stay_visible() {
    let build = workflow("UNUSED", "python scripts/build.py");
    for source in [
        "import os\nimport sys\nimport json\nprint(json.dumps({'ok': sys.version_info[0]}))",
        "from pathlib import Path\nprint(Path('x').exists())",
        "import re\nimport shutil\nimport logging\nlogging.info(re.compile('x').pattern or shutil.which('x'))",
    ] {
        let files = MemoryFiles([("scripts/build.py", source)].into());
        let result = unused_result(&build, files);
        assert_eq!((result.0, result.1), (1, 0), "{source}: {result:?}");
    }
}

#[test]
fn runtime_read_variables_are_never_unused() {
    for (var, script) in [
        ("PYTHONUNBUFFERED", "python scripts/build.py"),
        ("PYTHONPATH", "python scripts/build.py"),
        ("NODE_OPTIONS", "node scripts/build.mjs"),
        ("NODE_ENV", "node scripts/build.mjs"),
        ("TZ", "date"),
        ("TZ", "ls -la"),
        ("TMPDIR", "echo ok"),
        ("LANGUAGE", "echo ok"),
        ("HTTP_PROXY", "python scripts/build.py"),
        ("http_proxy", "python scripts/build.py"),
        ("HTTPS_PROXY", "echo ok"),
        ("https_proxy", "echo ok"),
        ("ALL_PROXY", "echo ok"),
        ("NO_PROXY", "echo ok"),
        ("no_proxy", "echo ok"),
        ("SSL_CERT_FILE", "echo ok"),
        ("ssl_cert_dir", "echo ok"),
    ] {
        let source = workflow(var, script);
        let files = MemoryFiles(
            [
                ("scripts/build.py", "print('ok')"),
                ("scripts/build.mjs", "console.log('ok');"),
            ]
            .into(),
        );
        let result = unused_result(&source, files);
        assert_eq!((result.0, result.1), (0, 0), "{var}/{script}: {result:?}");
    }
}
