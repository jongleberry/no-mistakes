const path = process.env.OUTER ? "./leaf" : process.env.INNER ? process.env.MOCK_PATH : "./other";
jest.doMock(path);
test("nested literal arm", () => expect(require("./other")).toBe("manual"));
