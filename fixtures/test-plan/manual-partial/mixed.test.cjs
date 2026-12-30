const flag = !process.env.MOCK_PATH;
jest.doMock(flag ? "./leaf" : process.env.MOCK_PATH);
test("literal arm", () => expect(require("./leaf")).toBe("manual"));
