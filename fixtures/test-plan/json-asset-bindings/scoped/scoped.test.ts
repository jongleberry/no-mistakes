import { expect, test } from 'vitest';
import { caption as readCaption } from './captions';

const caption = readCaption('shelf').scoped;
test('reads a shelf glaze', () => expect(caption('glaze')).toBe('Shelf glaze'));
