import { spawn } from 'node:child_process';

export function runClean() {
  return spawn('python3', ['python/producers/clean_producer.py']);
}
