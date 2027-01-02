import { renamed } from './forward.mjs';
import * as tasks from './forward.mjs';

export const callbacks = [renamed, tasks.qualified];
