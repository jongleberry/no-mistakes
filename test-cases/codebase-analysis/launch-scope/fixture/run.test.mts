import { spawnSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
spawnSync('node', [join(__dirname, 'first.mts')], { stdio: 'inherit' });

function launch() {
  spawnSync('node', [script], { stdio: 'inherit' });
}
const script = join(import.meta.dirname, 'late.mts');
launch();

{
  const __dirname = import.meta.dirname;
  spawnSync('node', [join(__dirname, 'direct.mts')], { stdio: 'inherit' });
}

function shadow(__dirname, script) {
  spawnSync('node', [join(__dirname, 'first.mts')], { stdio: 'inherit' });
  spawnSync('node', [script], { stdio: 'inherit' });
}
shadow(join(__dirname, 'other'), join(__dirname, 'other', 'first.mts'));

const missing = spawnSync('node', [join(import.meta.dirname, 'missing.mts')]);
console.log(missing.stderr.toString().includes('MODULE_NOT_FOUND'));
