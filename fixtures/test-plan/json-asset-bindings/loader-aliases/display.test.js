import { caption } from './captions';

test('shows the banner', () => expect(caption('kiln.banner')).toBe('Old banner'));
