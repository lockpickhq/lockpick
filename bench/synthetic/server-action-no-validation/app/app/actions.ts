"use server";
import { createClient } from "@/lib/supabase/server";

export async function updateProfile(id: string, values: any) {
  const supabase = await createClient();
  await supabase.from("profiles").update(values).eq("id", id);
}
