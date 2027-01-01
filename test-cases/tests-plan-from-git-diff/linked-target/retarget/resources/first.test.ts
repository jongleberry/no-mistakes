import { loadSync } from '@grpc/proto-loader';
loadSync('data.proto', { includeDirs: ['alias'] });
