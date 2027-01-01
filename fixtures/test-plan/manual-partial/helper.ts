import { wrapped } from "./bridge";
wrapped.doMock("./clock");
wrapped.doMock(process.env.MOCK_PATH ?? "./clock");
