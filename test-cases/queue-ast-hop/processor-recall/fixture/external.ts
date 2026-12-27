import { Worker } from 'bullmq';
import direct from './external-direct';
import renamed from './external-renamed';
new Worker('external-direct', direct);
new Worker('external-renamed', renamed);
