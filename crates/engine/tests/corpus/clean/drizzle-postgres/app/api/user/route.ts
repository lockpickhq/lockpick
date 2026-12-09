import { getUser } from "@/lib/db/queries";

export async function GET() {
  const user = await getUser();
  if (!user) return Response.json(null, { status: 401 });
  return Response.json({ id: user.id, email: user.email });
}
