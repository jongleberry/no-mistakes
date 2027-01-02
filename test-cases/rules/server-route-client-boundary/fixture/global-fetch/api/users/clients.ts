import * as globalThis from 'undici';
import request from 'node-fetch';

globalThis.fetch('/users');
request('/users');
