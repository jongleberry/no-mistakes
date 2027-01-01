import { test, expect } from '@playwright/test'
import { sample } from '../palette'
test('blue', async () => expect(await sample()).toBe(2))
