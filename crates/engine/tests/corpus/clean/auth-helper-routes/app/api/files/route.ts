import { createClient } from "@supabase/supabase-js";
import { getServerProfile } from "@/lib/server/helpers";

export async function POST(request: Request) {
  const profile = await getServerProfile();
  const { fileId } = await request.json();
  const admin = createClient(process.env.NEXT_PUBLIC_SUPABASE_URL!, process.env.SUPABASE_SERVICE_ROLE_KEY!);
  const { data } = await admin.from("file_items").select("*").eq("file_id", fileId).eq("user_id", profile.user_id);
  return Response.json(data);
}
