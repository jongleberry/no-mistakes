import { fromBuild } from '../build/out';
import { fromCoverage } from '../coverage/report';
import { fromDistFixture } from '../dist/fixtures/item';
import { fromTarget } from '../target/artifact';
export const run = () => [fromBuild(), fromCoverage(), fromDistFixture(), fromTarget()];
