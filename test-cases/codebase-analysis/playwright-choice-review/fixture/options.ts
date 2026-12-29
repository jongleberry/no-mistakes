export const none = { video: 'on' }
export const same = { baseURL: 'https://example.org/photo/' }
export const different = { baseURL: 'https://example.org/cart/' }
export const dynamic = { baseURL: process.env.SITE }
export const peer = { baseURL: 'https://example.org/photo/' }
export const quiet = { locale: 'en' }
export const deleted = { baseURL: 'https://example.org/cart/' }
delete deleted.baseURL
