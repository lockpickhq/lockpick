import { supabase } from "./client";
await supabase.from("leads").insert([{ email: "a@example.com" }]);
