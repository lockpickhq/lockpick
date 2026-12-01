import { createServerFn } from "@tanstack/react-start";
import { supabaseAdmin } from "@/lib/supabase/client.server";

export const listUsers = createServerFn({ method: "GET" }).handler(async () => {
  const { data } = await supabaseAdmin.auth.admin.listUsers();
  return data.users.length;
});
