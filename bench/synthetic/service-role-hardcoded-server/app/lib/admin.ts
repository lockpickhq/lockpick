import { createClient } from "@supabase/supabase-js";

export const admin = createClient("https://lockpickfixture0000.supabase.co", "{{JWT:service_role}}");
