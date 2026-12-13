import { readFileSync } from 'node:fs';

class DynamicSibling {
  accessor literal = readFileSync('resources/eager-deferred-method.txt', 'utf8');
  accessor dynamic = readFileSync(process.env.DYNAMIC_SIBLING_FILE ?? '', 'utf8');
}

const ctors: Record<string, new () => unknown> = { DynamicSibling };

class ActiveFactory {
  accessor child = new ctors['DynamicSibling']();
  accessor literal = readFileSync('resources/eager-object.txt', 'utf8');
}

export function makeActiveFactory() {
  return new ActiveFactory();
}
