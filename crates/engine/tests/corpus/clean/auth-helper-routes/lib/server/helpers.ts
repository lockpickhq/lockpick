import { createServerClient } from "@supabase/ssr";
import { cookies } from "next/headers";

export async function getServerProfile() {
  const store = await cookies();
  const supabase = createServerClient(process.env.NEXT_PUBLIC_SUPABASE_URL!, process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY!, {
    cookies: { getAll: () => store.getAll() },
  });
  const { data } = await supabase.auth.getUser();
  if (!data.user) throw new Error("User not found");
  const { data: profile } = await supabase.from("profiles").select("*").eq("user_id", data.user.id).single();
  if (!profile) throw new Error("Profile not found");
  return profile;
}
