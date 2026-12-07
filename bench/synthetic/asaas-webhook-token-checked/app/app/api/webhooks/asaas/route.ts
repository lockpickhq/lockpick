import { createClient } from "@supabase/supabase-js";

const admin = createClient(process.env.SUPABASE_URL!, process.env.SUPABASE_SERVICE_ROLE_KEY!);

export async function POST(req: Request) {
  if (req.headers.get("asaas-access-token") !== process.env.ASAAS_WEBHOOK_TOKEN) {
    return new Response("Unauthorized", { status: 401 });
  }
  const { event, payment } = await req.json();
  if (event === "PAYMENT_RECEIVED") {
    await admin.from("orders").update({ status: "paid" }).eq("id", payment.externalReference);
  }
  return Response.json({ received: true });
}
