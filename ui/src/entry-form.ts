export type EntryAmountIssue='positive'|'integer';
export type EntryAmountResult={error:null;amount:bigint}|{error:EntryAmountIssue};

// Match the native i64 integer-dollar grammar and accepted grouping spaces.
// Keep the original input for transport; this is a view-level validation result.
export function parseEntryAmount(raw:unknown):EntryAmountResult {
  const compact=String(raw??'').replace(/[ \u202f\u00a0]/g,'');
  if(compact==='')return {error:'positive'};
  if(!/^[+-]?\d+$/.test(compact))return {error:'integer'};
  if(compact.startsWith('-')||/^[+]?0+$/.test(compact))return {error:'positive'};
  const digits=compact.replace(/^\+?0*/,'');
  if(digits.length>19)return {error:'integer'};
  const amount=BigInt(digits);
  if(amount>9223372036854775807n)return {error:'integer'};
  return {error:null,amount};
}
