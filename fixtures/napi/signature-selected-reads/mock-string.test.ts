import { vi } from 'vitest'
vi.mock('./b', () => ({}))
import { run } from './b'
run()
