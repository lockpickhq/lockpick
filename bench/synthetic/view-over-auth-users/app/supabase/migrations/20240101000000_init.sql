create view public.user_emails as select id, email from auth.users;
create view public.my_orders with (security_invoker = true) as select * from public.orders;
