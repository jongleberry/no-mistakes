import { readFileSync } from 'node:fs';

const workflow = readFileSync('.github/workflows/ci.yml', 'utf8');
if (!workflow.includes('setup-backend')) {
  throw new Error('missing composite action reference');
}
