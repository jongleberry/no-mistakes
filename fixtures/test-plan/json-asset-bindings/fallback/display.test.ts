import { expect, test } from 'vitest';
import { caption as readCaption } from './captions';

test('displays the kiln banner', () => expect(readCaption('kiln.banner')).toBe('Old banner'));
