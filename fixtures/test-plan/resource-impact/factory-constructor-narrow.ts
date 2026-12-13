import { readFileSync } from 'node:fs';

function readActiveHelper() {
  const extra = readFileSync('resources/eager-static-field.txt', 'utf8');
  return extra + readFileSync(process.env.ACTIVE_HELPER_FILE ?? '', 'utf8');
}

const Active = class InternalActive {
  accessor literal = readFileSync('resources/eager-object.txt', 'utf8');
  accessor helper = readActiveHelper();
  accessor dynamic = readFileSync(process.env.ACTIVE_FILE ?? '', 'utf8');
};

export function makeActive() {
  return new Active();
}

class UnusedSibling {
  accessor status = ' unused '.trim();
  accessor literal = readFileSync('resources/eager-deferred-method.txt', 'utf8');
  accessor dynamic = readFileSync(process.env.UNUSED_FILE ?? '', 'utf8');

  constructor() {
    readFileSync('resources/exported-object-unused.txt', 'utf8');
    readFileSync(process.env.UNUSED_CTOR_FILE ?? '', 'utf8');
  }

  load() {
    readFileSync('resources/exported-default-nested-unused.txt', 'utf8');
    readFileSync(process.env.UNUSED_METHOD_FILE ?? '', 'utf8');
  }
}
