import { vi } from 'vitest'

function dynamicTarget() {
  return './src/client.ts'
}

vi.doMock(dynamicTarget(), () => ({}))
