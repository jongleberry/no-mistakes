function terminalLeaf(callback: () => void) { callback() }
export function terminalWrapper(callback: () => void) { terminalLeaf(callback) }
