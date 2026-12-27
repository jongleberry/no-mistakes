import { jest } from "@jest/globals";
jest.retryTimes(process.env.CI ? 2 : undefined);
jest.retryTimes({ count: 2 });
jest.retryTimes(process.env.CI ? process.env.RETRY : 2);
