import { createClient } from "@/lib/supabase/server";
import { supabaseAdmin } from "@/lib/supabase/admin";

export async function GET() {
  const supabase = await createClient();
  const { data: { user } } = await supabase.auth.getUser();
  if (!user) return new Response("Unauthorized", { status: 401 });
  if (user.app_metadata?.role !== "admin") return new Response("Forbidden", { status: 403 });
  const { data } = await supabaseAdmin.auth.admin.listUsers();
  return Response.json(data.users.map((u) => ({ id: u.id, email: u.email })));
}
