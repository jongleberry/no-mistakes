import { vi } from 'vitest'
vi.doMock('./b', () => ({}))
import { run } from './b'
run()
