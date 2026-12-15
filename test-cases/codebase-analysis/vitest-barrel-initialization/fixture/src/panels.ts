import { readFileSync } from 'node:fs'

function readPanelHelper() {
  return readFileSync('src/panel-helper.txt', 'utf8')
}

const Panel = class Internal {
  accessor value = readFileSync('src/panel.txt', 'utf8')
  accessor helper = readPanelHelper()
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

export function countPanelChecks() {
  const checks = [() => readFileSync('src/uncalled-closure.txt', 'utf8')]
  return checks.length
}

export function makePanelReader() {
  return () => readFileSync('src/returned-closure.txt', 'utf8')
}
