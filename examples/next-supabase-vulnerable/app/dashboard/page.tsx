"use client";

import { createClient } from "@supabase/supabase-js";
import { useEffect, useState } from "react";

const admin = createClient(
  process.env.NEXT_PUBLIC_SUPABASE_URL!,
  process.env.NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY!,
);

export default function Dashboard() {
  const [orders, setOrders] = useState<any[]>([]);
  useEffect(() => {
    admin.from("orders").select("*").then(({ data }) => setOrders(data ?? []));
  }, []);
  return <pre>{JSON.stringify(orders, null, 2)}</pre>;
}
