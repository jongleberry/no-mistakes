import { execute } from '@example/executor';

export class Report {
  run() {
    const { buildFilter } = require('../lib/helper');
    return execute(buildFilter());
  }
}
