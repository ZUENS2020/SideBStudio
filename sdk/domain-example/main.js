// A request yields a second invocation with input.response (UTF-8 text).
// The fixed URL does not include track or user data.
if (typeof input.response !== "string") {
  return { request: { domain: "example.org", path: "/" } };
}
return { message: "example.org 返回了 " + input.response.length + " 个字符" };
