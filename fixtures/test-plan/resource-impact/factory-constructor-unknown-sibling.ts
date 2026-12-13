import { readFileSync } from 'node:fs';

class SiblingPanel {
  accessor literal = readFileSync('resources/eager-deferred-method.txt', 'utf8');
  accessor dynamic = readFileSync(process.env.SIBLING_FILE ?? '', 'utf8');
}

function createSibling() {
  return new SiblingPanel();
}

const factories: Record<string, () => SiblingPanel> = { createSibling };

const Active = class InternalActive {
  accessor child = factories['createSibling']();
  accessor dynamicMethod = (this as Record<string, () => string>)['loadDynamic']();
  accessor literal = readFileSync('resources/eager-object.txt', 'utf8');
  accessor dynamic = readFileSync(process.env.ACTIVE_FILE ?? '', 'utf8');

  loadDynamic() {
    const extra = readFileSync('resources/button.txt', 'utf8');
    return extra + readFileSync(process.env.ACTIVE_METHOD_FILE ?? '', 'utf8');
  }
};

export function makeActive() {
  return new Active();
}
