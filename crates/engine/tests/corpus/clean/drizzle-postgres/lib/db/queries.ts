import { cookies } from "next/headers";
import { db } from "./drizzle";
import { users } from "./schema";
import { verifyToken } from "@/lib/auth/session";

export async function getUser() {
  const token = (await cookies()).get("session")?.value;
  if (!token) return null;
  const session = await verifyToken(token);
  return db.query.users.findFirst({ where: (u, { eq }) => eq(u.id, session.user.id) });
}
