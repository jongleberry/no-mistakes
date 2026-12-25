import { label } from '~labels.js';
import badges from '#badges';

export const header = (post, user) => [label(post), badges.label(user)];
