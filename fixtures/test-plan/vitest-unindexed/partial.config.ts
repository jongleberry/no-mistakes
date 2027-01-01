const sources = () => ['consumer.vue']
export default { test: { includeSource: ['helper.ts', ...sources()] } }
