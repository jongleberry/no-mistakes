import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { vi } from 'vitest'

vi.mock('./src/heavy')
vi.stubEnv('REPORT_DIR', mkdtempSync(join(tmpdir(), 'reports-')))
