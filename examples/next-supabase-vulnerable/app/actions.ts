"use server";

import { supabase } from "@/lib/supabase";

export async function updateOrderAddress(orderId: number, address: string) {
  await supabase.from("orders").update({ shipping_address: address }).eq("id", orderId);
}
