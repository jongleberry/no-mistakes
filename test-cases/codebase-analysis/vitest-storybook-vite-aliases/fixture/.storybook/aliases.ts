import { fileURLToPath } from 'node:url'

type AliasEntry = { find: string | RegExp; replacement: string }

const cardAlias: AliasEntry = {
  find: '@/components/Card',
  replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
}

const regexAliases: AliasEntry[] = [
  {
    find: /^@\/components\/Banner$/,
    replacement: fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url)),
  },
]

const mappedAliases: AliasEntry[] = ['@/components/TagA', '@/components/TagB'].map(find => ({
  find,
  replacement: fileURLToPath(new URL('../mocks/tag-stub.tsx', import.meta.url)),
}))

export function buildAliases(existing: AliasEntry[]): AliasEntry[] {
  return [cardAlias, ...regexAliases, ...mappedAliases, ...existing]
}
