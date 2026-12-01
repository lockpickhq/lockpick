"use server";
import { z } from "zod";
import { createClient } from "@/lib/supabase/server";

const Input = z.object({ name: z.string().max(80) });

export async function updateProfile(input: unknown) {
  const supabase = await createClient();
  const { data: { user } } = await supabase.auth.getUser();
  if (!user) throw new Error("Unauthorized");
  const values = Input.parse(input);
  await supabase.from("profiles").update(values).eq("id", user.id);
}
