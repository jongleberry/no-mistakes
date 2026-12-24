import { require } from './loader.mjs';

const { format } = require('./dates');

export const row = (post) => [format(post.date), require('./prices').format(post.price)];
