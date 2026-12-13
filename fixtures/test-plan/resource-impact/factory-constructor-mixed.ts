import { readFileSync } from 'node:fs';

const Active = class InternalActive {
  accessor status = ' ready '.trim();
  accessor literal = readFileSync('resources/eager-object.txt', 'utf8');
  accessor dynamic = readFileSync(process.env.ACTIVE_FILE ?? '', 'utf8');
};

export function makeActive() {
  return new Active();
}

class UnusedSibling {
  accessor literal = readFileSync('resources/eager-deferred-method.txt', 'utf8');
  accessor dynamic = readFileSync(process.env.UNUSED_FILE ?? '', 'utf8');
}
