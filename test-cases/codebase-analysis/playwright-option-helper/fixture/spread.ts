import { options } from './options';
import { patch } from './patch';

patch(...[options] as const);
