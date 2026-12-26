import { spawn } from 'node:child_process';

export function runLatin1() {
  return spawn('python3', ['python/producers/latin1_producer.py']);
}
