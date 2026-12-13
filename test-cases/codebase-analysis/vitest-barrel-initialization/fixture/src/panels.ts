import { readFileSync } from 'node:fs'

function readPanelHelper() {
  return readFileSync('src/panel-helper.txt', 'utf8')
}

const Panel = class Internal {
  accessor status = ' ready '.trim()
  accessor value = readFileSync('src/panel.txt', 'utf8')
  accessor helper = readPanelHelper()
  accessor dynamic = (this as Record<string, () => string>)['loadDynamic']()

  loadDynamic() {
    return readFileSync('src/panel-dynamic.txt', 'utf8')
  }
}

export function makePanel() {
  return new Panel()
}

class UnusedPanel {
  accessor value = readFileSync('src/unused-panel.txt', 'utf8')

  loadUnused() {
    return readFileSync('src/unused-panel-method.txt', 'utf8')
  }
}

class Base {
  accessor inherited = readFileSync('src/base.txt', 'utf8')
}

export class Child extends Base {}
