import * as path from 'node:path';
import * as url from 'node:url';
import { execFileSync } from 'node:child_process';

export function launch() {
  execFileSync('node', [entry], { stdio: 'inherit' });
}
const __dirname = path.dirname(url.fileURLToPath(import.meta.url));
export const entry = path.resolve(__dirname, 'direct.mts');
launch();

function redirected(url) {
  const __dirname = path.dirname(url.fileURLToPath(import.meta.url));
  execFileSync('node', [path.join(__dirname, 'first.mts')], { stdio: 'inherit' });
}
redirected({ fileURLToPath: () => path.join(__dirname, 'other', 'placeholder') });
