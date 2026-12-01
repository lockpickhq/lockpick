import { supabase } from "@/integrations/supabase/client";

export async function loadUsers() {
  const { data } = await supabase.auth.admin.listUsers();
  return data.users;
}
