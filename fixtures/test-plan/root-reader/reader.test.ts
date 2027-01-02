import { readFileSync } from 'node:fs'
import { test, expect } from 'vitest'
const contents = (file: string) => readFileSync(file, 'utf-8')
test('default count', () => expect(contents('assets/count.tf')).toMatch(/value = 2/))
