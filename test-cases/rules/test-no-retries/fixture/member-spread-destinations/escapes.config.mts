import { defineConfig } from 'vitest/config'

const named = { test: { projects: [{ test: { retry: 0 } }] } }
const copy = [...named.test.projects]
touch(copy)
const method = { test: { projects: [{ test: { retry: 0 } }] } };
[...method.test.projects].forEach(p => { p.test.retry = 2 })
const loop = { test: { projects: [{ test: { retry: 0 } }] } }
for (const p of [...loop.test.projects]) p.test.retry = 2
const direct = { test: { retry: 0 } }
touch(direct.test)
const object = { test: { coverage: { nested: { value: 0 } } } }
touch({ ...object.test.coverage })
const stored = { test: { coverage: { nested: { value: 0 } } } }
const settings = { ...stored.test.coverage }
settings.nested.value = 1

export default defineConfig({ test: { projects: [
  named,
  method,
  loop,
  direct,
  object,
  stored,
] } })
