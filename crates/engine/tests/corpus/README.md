# False-positive corpus

Every folder under `clean/` is a small, realistic project with **no** real
vulnerability. `tests/false_positives.rs` scans each one and fails on any
finding. When a scan of a real app reports something that is not a problem,
reduce it to the smallest code that still triggered it and add it here (and,
when one rule is to blame, as a `negative` case in that rule's yaml).

Files are written by hand for this corpus; none is copied from the apps
where the pattern was found. Fixture placeholders (`{{JWT:anon}}`,
`{{DEMOJWT:service_role}}`, `{{FILL:N}}`) are expanded at test time, so no
file here looks like a real credential.
