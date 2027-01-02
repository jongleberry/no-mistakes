import { vi } from 'vitest'
const original = await vi.importActual<typeof import('./b')>('./b')
original.run()
