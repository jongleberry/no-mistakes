import { describeAnimal as describe } from './src/animal';

test('owl', () => expect(describe({ id: 'owl' })).toBe('Hoot'));
