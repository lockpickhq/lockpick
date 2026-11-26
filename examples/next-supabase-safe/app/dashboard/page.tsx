"use client";

import { createBrowserClient } from "@supabase/ssr";
import { useEffect, useState } from "react";

const supabase = createBrowserClient(
  process.env.NEXT_PUBLIC_SUPABASE_URL!,
  process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY!,
);

export default function Dashboard() {
  const [orders, setOrders] = useState<any[]>([]);
  useEffect(() => {
    // RLS only returns the signed-in user's orders.
    supabase.from("orders").select("*").then(({ data }) => setOrders(data ?? []));
  }, []);
  return <pre>{JSON.stringify(orders, null, 2)}</pre>;
}
