import { projects } from './projects'
export default { test: { projects: [...projects, { test: { name: 'unit', include: ['*.test.ts'] } }] } }
