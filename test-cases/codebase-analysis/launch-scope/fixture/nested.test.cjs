function run() {
  function launch() {
    child.execFileSync('node', [entry], { stdio: 'inherit' });
  }
  const child = require('node:child_process');
  const { join } = require('node:path');
  const entry = join(__dirname, './late.mts');
  launch();

  {
    const __dirname = join(process.cwd(), 'other');
    child.spawnSync('node', [join(__dirname, 'first.mts')], { stdio: 'inherit' });
  }
}
run();
