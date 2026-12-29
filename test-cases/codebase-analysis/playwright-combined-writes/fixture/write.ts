import { combined, replaced } from './options'
import * as options from './options'

combined.baseURL = 'https://example.org/cart/'
replaced.page = async ({}, use) => use({ goto: async () => {} })
options.photo.baseURL = 'https://example.org/cart/'
