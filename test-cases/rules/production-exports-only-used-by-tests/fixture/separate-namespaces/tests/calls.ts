import { Label } from '../src/named';
import { Caption } from '../src/alias';
import render from '../src/default-name';

export function invoke() {
  const input = { title: 'example' };
  return [Label(input), Caption(input), render(input)];
}
