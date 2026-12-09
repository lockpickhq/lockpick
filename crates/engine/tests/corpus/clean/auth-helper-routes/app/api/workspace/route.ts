import { createClient } from "@supabase/supabase-js";
import { checkAuth } from "@/lib/server/helpers";

// QA2: the session is tested before the service-role client is used.
export async function DELETE(request: Request) {
  const session = await checkAuth();
  if (!session) throw new Error("not signed in");
  const { workspaceId } = await request.json();
  const admin = createClient(process.env.NEXT_PUBLIC_SUPABASE_URL!, process.env.SUPABASE_SERVICE_ROLE_KEY!);
  const { data } = await admin.from("workspaces").delete().eq("id", workspaceId).eq("user_id", session.user.id);
  return Response.json(data);
}
