import { NextResponse } from "next/server";
import { markPaid } from "@/lib/orders";

export async function POST(req: Request) {
  const event = await req.json();
  if (event.type === "checkout.session.completed") {
    await markPaid(event.data.object.metadata.orderId);
  }
  return NextResponse.json({ received: true });
}
