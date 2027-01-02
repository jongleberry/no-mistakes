import { subject } from './src/subject'
subject('vitest config caller')
export default {
  resolve: { alias: { 'runner-only': './src/subject.ts' } },
  test: { include: ['tests/**/*.test.ts'], setupFiles: ['./setup.ts'] },
}
