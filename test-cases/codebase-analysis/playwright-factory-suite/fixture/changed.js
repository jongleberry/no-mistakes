import { test as base } from '@playwright/test'

export function changed() {
  return base
}
changed = () => ({ use() {} })
