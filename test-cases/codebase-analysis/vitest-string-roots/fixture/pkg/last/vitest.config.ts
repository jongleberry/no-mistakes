import { mergeConfig } from 'vitest/config';
import { projects, root } from '../../shared';
export default mergeConfig(projects, root);
