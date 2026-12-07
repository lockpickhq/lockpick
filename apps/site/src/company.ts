// Who sells Lockpick. Filled in by the owner, never by an agent: the payment
// provider checks these against the company registration before it approves
// the account. While a field is empty the site leaves its line out (the
// contact page, the terms and the refund policy show only what is filled), and
// `npm run build` prints a warning listing what is missing.
export const COMPANY = {
  /** Razão social, exactly as in the CNPJ card. */
  legalName: "",
  /** CNPJ, formatted: 00.000.000/0000-00. */
  cnpj: "",
  /** Registered address: street, number, city, state, postal code. */
  address: "",
};

export const companyMissing = (Object.keys(COMPANY) as (keyof typeof COMPANY)[]).filter((k) => !COMPANY[k].trim());
