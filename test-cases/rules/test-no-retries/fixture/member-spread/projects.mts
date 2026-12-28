import { more } from './more.mts'

const base = {
  extends: true,
  test: { pool: 'forks', setupFiles: ['./a.mts'] },
}
const local = { files: ['./a.mts'] }
const single = { test: {} }
const direct = { test: { setupFiles: ['./a.mts'] } }
const imported = { test: {} }
const literal = { test: {} }
const typed = { test: { setupFiles: ['./a.mts'] } } satisfies SomeType
const deep = { test: { env: { unit: { hooks: { files: ['./a.mts'] } } } } }
const inherited = { test: { retry: 2, setupFiles: ['./a.mts'] } }
const override = { test: { setupFiles: ['./a.mts'] } }
const written = { test: { retry: 0 } }
written.test.retry = count
const escaped = { test: {} }
unknown(escaped)
const object = { test: { setupFiles: ['./a.mts'] } }
const argument = { test: { setupFiles: ['./a.mts'] } }

export const projects = [
  base,
  {
    ...base,
    test: { ...base.test, name: 'x', setupFiles: ['./b.mts', ...base.test.setupFiles] },
  },
  single,
  { ...single, test: { ...single.test, setupFiles: ['./b.mts', ...local.files] } },
  direct,
  { ...direct, test: { ...direct.test, setupFiles: direct.test.setupFiles } },
  imported,
  { ...imported, test: { ...imported.test, setupFiles: ['./b.mts', ...more.test.files] } },
  literal,
  { ...literal, test: { ...literal.test, setupFiles: ['./b.mts'] } },
  typed,
  { ...typed, test: { ...typed.test, setupFiles: [...typed.test.setupFiles] } },
  deep,
  { ...deep, test: { ...deep.test, setupFiles: [...deep.test.env.unit.hooks.files] } },
  inherited,
  { ...inherited, test: { ...inherited.test, setupFiles: [...inherited.test.setupFiles] } },
  override,
  { ...override, test: { ...override.test, retry: 2, setupFiles: [...override.test.setupFiles] } },
  written,
  escaped,
  object,
  { ...object, test: { ...object.test, metadata: { ...object.test.setupFiles } } },
  argument,
  { ...argument, test: { ...argument.test, setupFiles: unknown(argument.test.setupFiles) } },
]
