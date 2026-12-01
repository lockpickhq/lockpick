import { createClient } from "@/lib/supabase/server";

// Analytics events for the newsletter: event.type is "customer.subscription.created" in our own schema.
export async function POST(req: Request) {
  const supabase = await createClient();
  const { data: { user } } = await supabase.auth.getUser();
  if (!user) return new Response("Unauthorized", { status: 401 });
  const event = await req.json();
  if (event.type === "customer.subscription.created") {
    await supabase.from("newsletter").insert({ user_id: user.id });
  }
  return Response.json({ ok: true });
}
