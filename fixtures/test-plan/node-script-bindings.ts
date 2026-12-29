import * as child from 'node:child_process';
import path from 'node:path';

const entry = path.resolve(import.meta.dirname, 'tools', 'run.mts');
child.spawnSync('node', [entry]);
child.execFileSync('node', [path.join(__dirname, 'second.js')]);

function shadow(entry, __dirname) {
  child.spawnSync('node', [entry]);
  child.execFileSync('node', [path.resolve(__dirname, 'hidden.js')]);
}

child.spawnSync('node', [path.resolve(__dirname, '/absolute.js')]);
child.spawnSync('node', ['--eval', entry]);
child.execFileSync('node', []);
child.execFileSync('node');
child.spawnSync('echo', [entry]);
child.spawnSync('node', [process.env.FILE]);
