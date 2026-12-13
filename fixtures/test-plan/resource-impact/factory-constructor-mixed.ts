import { readFileSync } from 'node:fs';

function readActiveHelper() {
  const extra = readFileSync('resources/eager-static-field.txt', 'utf8');
  return extra + readFileSync(process.env.ACTIVE_HELPER_FILE ?? '', 'utf8');
}

function readDynamicHelper() {
  const extra = readFileSync('resources/page.txt', 'utf8');
  return extra + readFileSync(process.env.DYNAMIC_HELPER_FILE ?? '', 'utf8');
}

const dispatch: Record<string, () => string> = { readDynamicHelper };

const Active = class InternalActive {
  accessor status = ' ready '.trim();
  accessor literal = readFileSync('resources/eager-object.txt', 'utf8');
  accessor helper = readActiveHelper();
  accessor dynamicMethod = (this as Record<string, () => string>)['loadDynamic']();
  accessor dynamicFn = dispatch['readDynamicHelper']();
  accessor dynamic = readFileSync(process.env.ACTIVE_FILE ?? '', 'utf8');

  loadDynamic() {
    const extra = readFileSync('resources/button.txt', 'utf8');
    return extra + readFileSync(process.env.ACTIVE_METHOD_FILE ?? '', 'utf8');
  }
};

export function makeActive() {
  return new Active();
}

class UnusedSibling {
  accessor literal = readFileSync('resources/eager-deferred-method.txt', 'utf8');
  accessor dynamic = readFileSync(process.env.UNUSED_FILE ?? '', 'utf8');

  static load() {
    const extra = readFileSync('resources/url.txt', 'utf8');
    return extra + readFileSync(process.env.STATIC_MEMBER_FILE ?? '', 'utf8');
  }

  constructor() {
    readFileSync('resources/exported-object-unused.txt', 'utf8');
    readFileSync(process.env.UNUSED_CTOR_FILE ?? '', 'utf8');
  }

  load() {
    readFileSync('resources/exported-default-nested-unused.txt', 'utf8');
    readFileSync(process.env.UNUSED_METHOD_FILE ?? '', 'utf8');
  }
}
