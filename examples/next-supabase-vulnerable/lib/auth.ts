import jwt from "jsonwebtoken";

export function createSession(userId: string) {
  return jwt.sign({ sub: userId }, "my-super-secret-jwt-key-2024", { expiresIn: "7d" });
}
