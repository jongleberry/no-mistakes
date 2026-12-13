import { readFileSync } from 'node:fs'

class SiblingPanel {
  accessor value = readFileSync('src/dynamic-sibling.txt', 'utf8')
}

function createSibling() {
  return new SiblingPanel()
}

const factories: Record<string, () => SiblingPanel> = { createSibling }

const DynamicPanel = class InternalDynamic {
  accessor child = factories['createSibling']()
  accessor value = readFileSync('src/dynamic-panel.txt', 'utf8')
}

export function makeDynamicPanel() {
  return new DynamicPanel()
}
