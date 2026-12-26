import { spawn } from 'node:child_process';

export function runTask() {
  return spawn('python3', ['python/task.py']);
}
