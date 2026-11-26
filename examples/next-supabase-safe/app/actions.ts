"use server";

import { z } from "zod";
import { createSupabaseServer } from "@/lib/supabase/server";

const AddressInput = z.object({
  orderId: z.number().int().positive(),
  address: z.string().min(5).max(300),
});

export async function updateOrderAddress(input: unknown) {
  const supabase = await createSupabaseServer();
  const { data: { user } } = await supabase.auth.getUser();
  if (!user) throw new Error("Unauthorized");

  const { orderId, address } = AddressInput.parse(input);
  await supabase
    .from("orders")
    .update({ shipping_address: address })
    .eq("id", orderId)
    .eq("user_id", user.id);
}
