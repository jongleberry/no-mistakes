import { expect, test } from 'vitest';
import { caption as readCaption } from './captions';

test('displays a banner', () => expect(readCaption('kiln.banner').text).toBe('Old banner'));
