import { trim } from './edges';

self.onmessage = (event) => self.postMessage(trim(event.data));
