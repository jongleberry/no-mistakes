import { mergeConfig } from 'vitest/config';
export default mergeConfig({ test: { root: './apps' } }, { test: { projects: ['./a'] } });
