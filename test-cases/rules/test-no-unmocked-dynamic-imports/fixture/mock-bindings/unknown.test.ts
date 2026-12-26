import { test } from 'vitest'
import { jest } from 'custom-runner'

jest.mock('two', () => ({}))
test('unknown receiver', async () => await import('two'))
