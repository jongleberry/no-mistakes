import { expect, test } from 'vitest';
import { caption as readCaption } from './captions';

function render(readCaption: (value: string) => string) {
  return readCaption('kiln.banner');
}

test('accepts a formatter', () => expect(render(String)).toBe('kiln.banner'));
test('formats a glaze', () => expect(readCaption('glaze')).toBe('Glaze'));
