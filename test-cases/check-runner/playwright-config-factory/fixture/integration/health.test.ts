import { describe, it } from 'vitest';
import { renderRoute } from './route-harness';

describe('health route', () => {
  it('renders health', () => {
    renderRoute('/health');
  });
});
