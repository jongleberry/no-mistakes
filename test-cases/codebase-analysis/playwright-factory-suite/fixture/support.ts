import { test as base } from '@playwright/test'

export function createCartTest() {
  return base.extend({})
}

export function makeOptions() {
  return { page: async ({}, use) => use({}) }
}

export function createMiddleware() {
  return { use: (_options: unknown) => {} }
}

export const derived = () => base.extend({})
export const changeBase = () => ({ baseURL: 'https://example.org/cart/' })
export const settings = { page: async ({}, use) => use({}) }
export const harmless = function () {
  return { locale: 'en' }
}

export function configurable(name: string) {
  return base.extend({ name })
}

const receiver = { use: (_options: unknown) => {} }
export function createReceiver() {
  return receiver
}
