import { createClient } from "@supabase/supabase-js";

const SUPABASE_URL = "https://lockpickfixture0000.supabase.co";
const SUPABASE_PUBLISHABLE_KEY = "{{JWT:anon}}";

export const supabase = createClient(SUPABASE_URL, SUPABASE_PUBLISHABLE_KEY);
