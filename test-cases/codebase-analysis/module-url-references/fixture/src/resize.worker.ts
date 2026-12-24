import { halve } from "./pixels";

self.onmessage = ({ data }: MessageEvent<number>) => self.postMessage(halve(data));
