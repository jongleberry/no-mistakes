const config = { basePath: '/docs' }
const pick = config => config.next

const nullish = { next: config ?? {} }
const logical = { next: config || {} }
const template = { next: `mount: ${config.basePath}` }
const sequence = { next: (0, config) }
const parenthesized = { next: (config) }
const cast = { next: config as object }
const spread = { next: { ...config } }
const closure = { next: () => config }
const parameter = { next: config => config }
const local = { next: function () { const config = {}; return config } }
const sibling = { next: [config => config, () => config] }
