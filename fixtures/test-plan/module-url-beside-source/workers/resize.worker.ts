import { halve } from './pixels';

self.onmessage = (event) => self.postMessage(halve(event.data));
