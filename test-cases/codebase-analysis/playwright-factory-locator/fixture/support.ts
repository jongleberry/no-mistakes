import { test as base } from '@playwright/test'

export function createCartTest() {
  return base.extend({})
}

export function makeOptions() {
  return { page: async ({}, use) => use({}) }
}
