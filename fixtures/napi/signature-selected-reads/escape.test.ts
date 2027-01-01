import { vi } from 'vitest'
import * as api from './b'
vi.spyOn(api, 'skip')
consume(api)
