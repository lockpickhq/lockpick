import { createClient } from "@supabase/supabase-js";

const admin = createClient(process.env.SUPABASE_URL!, process.env.SUPABASE_SERVICE_ROLE_KEY!);

export async function POST(req: Request) {
  const body = await req.json();
  if (body.action === "payment.updated" && body.data?.status === "approved") {
    await admin.from("orders").update({ status: "paid" }).eq("payment_id", body.data.id);
  }
  return new Response(null, { status: 200 });
}
