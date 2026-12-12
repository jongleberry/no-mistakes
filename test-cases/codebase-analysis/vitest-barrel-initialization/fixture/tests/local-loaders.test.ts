import { expect, test } from 'vitest'
import { loadBoot, loadConfig, loadRequired, loadSetting } from '../src/local-loaders'

test('uses local loaders', async () => {
  expect((await loadBoot()).status).toBe('ready')
  expect(loadSetting()).toBe('ready')
  expect(loadConfig().status).toBe('ready')
  expect(loadRequired().status).toBe('ready')
})
