import jwt from "jsonwebtoken";

export function issue(userId: string) {
  return jwt.sign({ sub: userId }, "my-super-secret-signing-key", { expiresIn: "7d" });
}

export function check(token: string) {
  return jwt.verify(token, process.env.JWT_SECRET!);
}
