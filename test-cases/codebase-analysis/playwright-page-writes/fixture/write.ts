import { remotePage, remoteBase, remoteUnknown } from './options'

const customPage = async ({}, use) => use({ goto: async () => {} })
const key = process.env.OPTION_KEY

remotePage.page = customPage
remoteBase.baseURL = 'https://example.org/cart/'
remoteUnknown[key] = customPage
