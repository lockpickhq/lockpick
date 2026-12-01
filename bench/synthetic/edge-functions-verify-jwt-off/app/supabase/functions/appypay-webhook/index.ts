import { createClient } from "npm:@supabase/supabase-js@2";

Deno.serve(async (req) => {
  const body = await req.json();
  const admin = createClient(Deno.env.get("SUPABASE_URL")!, Deno.env.get("SUPABASE_SERVICE_ROLE_KEY")!);
  if (body.status === "SUCCESS") {
    await admin.from("orders").update({ paid: true }).eq("id", body.merchantTransactionId);
  }
  return new Response("ok");
});
