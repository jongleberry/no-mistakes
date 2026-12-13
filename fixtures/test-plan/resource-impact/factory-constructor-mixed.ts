import { readFileSync } from 'node:fs';

function readActiveHelper() {
  const extra = readFileSync('resources/eager-static-field.txt', 'utf8');
  return extra + readFileSync(process.env.ACTIVE_HELPER_FILE ?? '', 'utf8');
}

const Active = class InternalActive {
  accessor status = ' ready '.trim();
  accessor literal = readFileSync('resources/eager-object.txt', 'utf8');
  accessor helper = readActiveHelper();
  accessor dynamic = readFileSync(process.env.ACTIVE_FILE ?? '', 'utf8');
};

export function makeActive() {
  return new Active();
}

class UnusedSibling {
  accessor literal = readFileSync('resources/eager-deferred-method.txt', 'utf8');
  accessor dynamic = readFileSync(process.env.UNUSED_FILE ?? '', 'utf8');
}
