import { test as base } from '@playwright/test'
import './write'
import { remotePage, remoteBase, remoteUnknown } from './options'

const customPage = async ({}, use) => use({ goto: async () => {} })
const key = process.env.OPTION_KEY

const localPage = { baseURL: 'https://example.org/photo/' }
const localBase = { baseURL: 'https://example.org/photo/' }
const localUnknown = { baseURL: 'https://example.org/photo/' }
localPage.page = customPage
localBase.baseURL = 'https://example.org/cart/'
localUnknown[key] = customPage

export const localPageTest = base.extend(localPage).extend({ baseURL: 'https://example.org/checkout/' })
export const localBaseTest = base.extend(localBase).extend({ baseURL: 'https://example.org/checkout/' })
export const localUnknownTest = base.extend(localUnknown).extend({ baseURL: 'https://example.org/checkout/' })
export const remotePageTest = base.extend(remotePage).extend({ baseURL: 'https://example.org/checkout/' })
export const remoteBaseTest = base.extend(remoteBase).extend({ baseURL: 'https://example.org/checkout/' })
export const remoteUnknownTest = base.extend(remoteUnknown).extend({ baseURL: 'https://example.org/checkout/' })
