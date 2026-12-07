import { createClient } from "@supabase/supabase-js";

const admin = createClient(process.env.SUPABASE_URL!, process.env.SUPABASE_SERVICE_ROLE_KEY!);

// Asaas calls this when a Pix or boleto is paid.
export async function POST(req: Request) {
  const { event, payment } = await req.json();
  if (event === "PAYMENT_RECEIVED" || event === "PAYMENT_CONFIRMED") {
    await admin.from("orders").update({ status: "paid" }).eq("id", payment.externalReference);
  }
  return Response.json({ received: true });
}
