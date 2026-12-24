# Support providers: eligibility, receipt intake, manual reconciliation
Research checked **24 December 2026**. No financial provider or actual checkout has been activated. NEXORA is an independent free, AI-assisted software project, not a gaming server or charitable organization. Donations do not buy features, priority, gaming assets, or access. Acknowledgment and cosmetic recognition are opt-in only. Recheck provider terms, residency, payment restrictions and tax treatment before any activation; this document is not accounting or legal advice.

## Priority and coverage

| Platform | Ukrainian creator | Supporters / cost | Integration status |
| --- | --- | --- | --- |
| **Donatello (preferred)** | Adults resident in Ukraine, with a physical-person program or FOP program **if accepted**. Rules explicitly disallow primarily AI-created apps/SaaS/bots; using AI in a supporting role is not necessarily forbidden. Do not assume NEXORA is eligible. | The site describes international card support generally, with payment/risk restrictions. UA, KZ and US card coverage must be confirmed; no claim of RF coverage. Physical-person partner program publishes 2% acquiring + 6% service, 18% PIT + 5% military levy, illustrating 690 UAH net for 1,000 UAH support. Other integrations do NOT share its tax-agent treatment. | Dormant hosted creator link and admin reconciliation only. No independently verified public signed webhook contract. Written provider acceptance and verified creator page ownership required. |
| Ko-fi | Direct creator payout to PayPal or Stripe. Ukraine is **not** in Stripe's directly supported onboarding list, and PayPal officially lists Ukraine as send-only for third-party seller integrations. Ukrainian P2P expansion did not establish commercial receiving eligibility. | One-off tips may have 0% Ko-fi fee outside Contributor mode, separate processing fees. Actual coverage depends on permitted payment account and processor. | Dormant hosted link, verified-token receipt intake for non-subscription donations; enable only after actual lawful account eligibility confirmed. |
| WayForPay | Merchant activation requires business verification, agreement and payout eligibility; conditional on FOP/legal entity. | Officially supports international card acquiring outside RF/RB issuer restrictions; charged UAH with conversion. Current Donate page tariff 2%. | Dormant hosted Donate link and HMAC-authenticated private event intake. |
| monobank personal Банка | Personal jars can collect funds toward personal goals without creating a merchant account. **Bank must confirm noncommercial support for this specific project is allowed**, and donor/tax classification must be confirmed. Personal accounts cannot be used for business or independent professional activities. | Ukrainian cards; some foreign cards may work subject to bank risk screening, not guaranteed in KZ/US. Current tariff lists 2% on eligible foreign-card Jar top-ups. | Dormant verified Jar share link, manual review only. No personal banking API access, tokens, or statement scraping. |
| Patreon (secondary candidate) | Current direct local payout list specifically includes Ukraine / UAH. PayPal payout unavailable for Ukrainian creators; payout and tax onboarding still required. | New creators' platform fee 10%, plus processing/FX/withdrawal fees as applicable. No RF promise. | Not selected; no implementation. Author previously preferred a simple support page rather than content subscriptions. |
| CoinGate (optional future crypto) | Current supported business registration regions include Ukraine; freelancer verification still requires sole-trader/tax evidence. Legal and tax eligibility for NEXORA **unconfirmed**. | Base merchant processing fee 1%, additional conversion/payout/network costs. Explicitly excludes Russian/Belarusian and sanctioned/restricted territories; KZ/US donor availability unconfirmed. | No links, routes, wallets or payment capability. Reassess if a genuinely lawful model is selected. |

There is no verified compliant platform here that accepts all UA/KZ/RU/US donors to a Ukrainian creator. Nationality alone is not the same as residence, issuing bank, geographic origin or a sanctions designation. Let approved providers enforce their actual restrictions; never advertise unsupported countries, misrepresent residence or use personal transfers/crypto to circumvent a restriction. No account in another country, third-party recipient, wallet or provider permission may be implied.

Buy Me a Coffee's creator payout list omits Ukraine and Kazakhstan; the author meant Ko-fi anyway. GitHub Sponsors' supported recipient regions omit Ukraine and Kazakhstan. These have no activation path in this change.

## Donatello question for the creator to send first (not sent by this project)

> Доброго дня! Розробляю NEXORA — незалежний безоплатний Windows-застосунок для обліку ігрового прогресу в Majestic RP. Проєкт активно використовує ШІ для написання коду; я визначаю вимоги, перевіряю та підтримую результат. Хочу приймати добровільну фінансову підтримку розвитку як автор з України. Плановані відзнаки — лише косметичні, без платного доступу до функцій та ігрових привілеїв. Чи дозволяєте саме такий проєкт за вашими чинними правилами?
>
> Чи доступні платежі з України, Казахстану і США, які країни та картки обмежені? Які вимоги до фізичної особи або ФОП, комісії та виплати? Якщо співпраця можлива, чи надаєте офіційну документацію API/webhook (перевірка підпису, ID операції, повернення, тестування)? Дякую!

Use the official verification/support route at <https://donatello.to/verification>. Give a truthful description and public project link; never disguise AI development as human-only. If the answer is no, stop there. If the answer is yes, keep the written approval, complete official onboarding directly (verified identity, UAH account, agreement, signature as required), verify public creator URL belongs to NEXORA's owner, confirm payout/tax terms and exact available payer countries. Never post private documents, account credentials, or banking tokens in project chat.

## Dormant backend: architecture and controls

Existing `support_intents`, `support_payments`, `support_refunds`, tiers, moderation, claims and test rows remain unchanged. Apply the separate **additive** `cloud/worker/supporters-providers-schema.sql` after the original `supporters-schema.sql`, in a separate QA database first; take a production backup and obtain deployment approval before any real migration. The new private `support_provider_events` records only normalized payment/status/refund reports, and live recording audit triggers are additive. A missing migration fails closed. There is no reason to migrate real financial data or enable anything before onboarding.

- `GET /supporters` continues public hall semantics. The `providers` array is **empty by default**; after explicit activation it contains `{id,label,url}` objects only, exact hosted HTTPS creator URLs, no credentials/port/query/fragment. A link is not a receipt or authorization.
- `POST /supporters/webhook/wayforpay`: authentication per official callback HMAC-MD5; merchant verified; two-decimal money validated without rounding; official signed ACK. No unsigned donor name, timestamps, fees, card metadata, phone, or email persisted.
- `POST /supporters/webhook/kofi`: verify the official example's bearer verification token using constant-time digest comparison; support one-time donation only. Accept JSON and single-field URL-encoded `data` JSON; verify the actual delivery transport in isolated account-dashboard QA. Duplicate transaction observations do not duplicate money; inconsistent reports conflict. Ko-fi webhook does not report reversals or subscription cancellation, and the documented example has no reliable live/test flag. Dashboard test events must be sent to an isolated QA DB/endpoint/credentials with explicit provider test mode, **never** a production inbox. Refunds and actual settlement need separate review.
- No Donatello webhook is implemented: obtain direct official protocol documents before adding one, do not infer private endpoints or trust unofficial wrappers. Donatello and mono are manual-only.
- No event creates a payment, public entry, role, privilege, claim, or entitlement. No provider redirect, on-site "paid" button, donor-supplied amount or pseudonym is settlement proof. Provider-facing callbacks do not return private details. Store no raw provider bodies or financial credentials.

### Configuration (examples of names, not real credentials)

Keep all gates absent or disabled until actual written/verified provider eligibility and user approval. Set nonsecret config via deployment variables and credentials via Cloudflare Worker secrets; never put them in repository, public UI, or URLs. Set explicit `SUPPORTERS_PROVIDER_TEST_MODE=1` for isolated synthetic/dashboard QA and `=0` only for approved real intake.

| Purpose | Required values |
| --- | --- |
| Provider receipt intake | `SUPPORTERS_PROVIDER_INTAKE=1`, explicit `SUPPORTERS_PROVIDER_TEST_MODE=0/1`, D1 migration, provider approval/config |
| Public hosted support links | All above, `SUPPORTERS_PROVIDER_LINKS=1`, provider URL verified as owner-controlled, explicit provider test mode 0 |
| Donatello manual-only | `SUPPORTERS_DONATELLO_APPROVED=1`, `SUPPORTERS_DONATELLO_URL`, `SUPPORTERS_MANUAL_REVIEW=1`. Creator URL form `https://donatello.to/<slug>` |
| WayForPay | `SUPPORTERS_WAYFORPAY_APPROVED=1`, `SUPPORTERS_WAYFORPAY_MERCHANT`, `SUPPORTERS_WAYFORPAY_SECRET`, `SUPPORTERS_WAYFORPAY_URL` (exact hosted Donate page `https://secure.wayforpay.com/donate/<slug>`) |
| Ko-fi | `SUPPORTERS_KOFI_APPROVED=1`, `SUPPORTERS_KOFI_TOKEN`, `SUPPORTERS_KOFI_URL` (creator page, ko-fi.com or www.ko-fi.com) |
| mono-jar manual-only | `SUPPORTERS_MONO_JAR_APPROVED=1`, `SUPPORTERS_MONO_JAR_URL` (exact `https://send.monobank.ua/jar/<id>`), `SUPPORTERS_MANUAL_REVIEW=1`. No bank API token |
| Generic independently verified manual record | `SUPPORTERS_MANUAL_APPROVED=1`, `SUPPORTERS_MANUAL_REVIEW=1` (does not publish a payment link) |

Public links remain hidden for all test configurations, and fixture mode blocks live receipt intake. Worker compatibility date remains 2026-12-01, which provides Node-compatible crypto and buffer APIs by default ([Cloudflare runtime documentation](https://developers.cloudflare.com/workers/runtime-apis/nodejs/crypto/)). Turn off public link and intake gates immediately on suspected provider permission, verification, settlement or credential failure. Do not share the actual webhook secret with donors. Credential rotation, provider-specific dashboard delivery, D1 backups and actual approved sandbox checks are operational steps, not actions performed here.

### Admin reconciliation (recording only, not transferring money)

Both exact POST routes require the existing server-side `Authorization: Bearer <SUPPORTERS_ADMIN_KEY>`, `SUPPORTERS_MANUAL_REVIEW=1`, explicit provider test mode 0, fixture test mode not active, migrated D1, and the appropriate provider approval flag. This does NOT call external payment/banking APIs to execute a payment/refund. All examples are fictional; test them against temporary SQLite only.

1. Independently review the provider dashboard and actual bank/settlement statement. Verify receipt ID, currency, original gross amount, actual date, refund/chargeback status, donor association and informed permission to enter the public supporter hall. Record no email, card number, phone, bank details, donor legal name or original private statement in NEXORA. Keep necessary accounting evidence securely outside the public project. Respect donor requests to stay entirely private; do not create a public-hall entry without permission, even anonymously.
2. `POST /supporters/admin/reconcile-payment` with keys:

~~~json
{
  "provider": "donatello",
  "transaction": "synthetic-unique-reference",
  "amount": 600,
  "currency": "USD",
  "paidAt": 1798113600,
  "participant": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
  "nickname": "QA supporter",
  "anonymous": false,
  "hideAmount": false,
  "settlementReviewed": true,
  "identityReviewed": true,
  "publicationConsent": true
}
~~~

`amount` is gross integer minor units (600 = 6.00 USD). USD/EUR/UAH/KZT supported; date is Unix seconds, historic rate fetched from the NBU on the corresponding Kyiv calendar date (USD fixed ratio). Optional `feeMinor` and `netMinor` must both be verified same-currency values summing exactly to gross; omit both if taxes/fees/withholding or conversions prevent that or are unavailable. Do not infer them from advertising. `participant` is a verified pseudonymous internal identity, **not proof of ownership of a NEXORA public profile**. Profile linkage/cosmetic role consent must be verified separately and must never expose anonymous donors.

The transaction and intent insert atomically; repeated exact request returns a duplicate without new credit; mismatched existing data or contradictory private payment reports return conflict. No client-supplied exchange rate. Duplicate nicknames alone cannot establish identity.

3. `POST /supporters/admin/reconcile-refund` only after actual refund/chargeback is independently confirmed:

~~~json
{
  "provider": "donatello",
  "transaction": "synthetic-unique-reference",
  "refund": "synthetic-refund-reference",
  "amount": 200,
  "refundedAt": 1798113660,
  "settlementReviewed": true
}
~~~

Only recorded live payments of the matching provider may be refunded; deduplicated reference, refund date cannot precede payment date, total refundable amount cannot exceed original gross. Existing ledger reprojects net supporter status on recorded refunds. Never run this route to perform a refund; it does not send funds. Review the private incoming report ledger and provider dashboard routinely; until a later refund/dispute is manually reviewed, displayed net amounts may be stale. Disable new support links and promptly moderate/hide affected donor entries if an unresolved dispute makes the public hall misleading. No automatic decisions about settlement or roles from unsigned data.

### Optional crypto later

The Ukrainian tax service states virtual-asset legal/tax treatment is still evolving and that income can be declarable; single-tax FOP cannot simply accept crypto as business payment. Ask bank/accountant and approved provider which actual rails are permitted for the creator's tax status. A future crypto provider integration must verify KYC/AML, permitted sender jurisdictions, signed callback and independent final status lookup, exact asset/network/amount, irreversible confirmation and documented historical fiat valuation. There are no live wallet addresses, network selection, custody, private keys, seed phrases, receiving/transferring crypto, or workaround paths in this implementation. A public receive address, if ever lawful and explicitly approved, is not enough to assume settlement/identity or a public supporter role.

## Official sources

- [Donatello creator rules](https://donatello.to/rules), [individual program/costs/tax conditions](https://donatello.to/individuals), [verification/creator URL](https://donatello.to/verification), [overview](https://donatello.to/).
- [Ko-fi payment methods](https://help.ko-fi.com/hc/en-us/articles/24482435253661-What-payment-methods-are-available-on-Ko-fi), [fee policy](https://help.ko-fi.com/hc/en-us/articles/360002506494-Does-Ko-fi-take-a-fee), [webhook](https://help.ko-fi.com/hc/en-us/articles/360004162298-Does-Ko-fi-have-an-API-or-webhook), [official example payload](https://help.ko-fi.com/hc/article_attachments/41131794746269), [refund handling](https://help.ko-fi.com/hc/en-us/articles/7733731935773-How-to-issue-a-refund).
- [Stripe geographic support](https://stripe.com/global), [PayPal seller integration eligibility](https://developer.paypal.com/platforms/seller-onboarding), [PayPal Ukrainian P2P announcement](https://newsroom.paypal-corp.com/2022-03-Expanding-PayPals-Money-Services-To-Help-Ukraine-Humanitarian-Efforts), [Russia service suspension](https://newsroom.paypal-corp.com/2022-03-05-paypal-ceo-dan-schulman-message-ukraine).
- [WayForPay activation](https://help.wayforpay.com/uk/view/1737806), [Donate](https://wayforpay.com/uk/donate), [international card restrictions and currencies](https://help.wayforpay.com/view/1737828), [merchant callback](https://wiki.wayforpay.com/en/view/852102).
- [monobank Jar](https://monobank.ua/banka), [tariffs](https://monobank.ua/en/taryfy#page=33), [personal API scope](https://api.monobank.ua/docs/index.html), [corporate API](https://api.monobank.ua/docs/corporate.html), [Base creator terms](https://monobank.ua/pdf/umovy-2026-12-11.pdf#page=134).
- [NBU personal-account restrictions](https://bank.gov.ua/admin_uploads/law/29072022_162.pdf), [NBU martial-law financial restrictions](https://bank.gov.ua/admin_uploads/law/Resolution_24022022_18_kp_eng.pdf), [tax authority on P2P income](https://dp.tax.gov.ua/media-ark/news-ark/997803.html), [2026 tax declarations](https://tax.gov.ua/deklaratsiyna-kampaniya-2026/informatsiyni-povidomlennya/print-977250.html), [tax authority on virtual assets](https://vin.tax.gov.ua/media-ark/news-ark/1073408.html), [FOP tax authority crypto restrictions](https://kherson.tax.gov.ua/media-ark/news-ark/print-1010034.html).
- [Patreon international payouts, including Ukraine UAH](https://support.patreon.com/hc/en-us/articles/39694936541965-Payouts-guide-for-creators-outside-of-the-US), [new creator fees](https://support.patreon.com/hc/en-us/articles/36426991446797-A-standard-platform-fee-for-new-creators-effective-after-August-4-2025), [sanctions](https://support.patreon.com/hc/en-us/articles/360038061371-Sanctions-Policy).
- [CoinGate supported business regions](https://coingate.com/supported-countries), [sole trader verification](https://support.coingate.com/hc/en-us/articles/4402499294098-Can-freelancers-verify-a-business-account), [fees](https://coingate.com/pricing), [restricted sender and payout regions](https://support.coingate.com/hc/en-us/articles/23236010880412-Countries-and-territories-not-supported-for-payments).
- [Buy Me a Coffee payout list](https://help.buymeacoffee.com/en/articles/6258038-supported-countries-for-payouts-on-buy-me-a-coffee), [GitHub Sponsors supported regions](https://docs.github.com/en/sponsors/getting-started-with-github-sponsors/about-github-sponsors).

## Local verification

`node --test cloud/worker/*.test.mjs` uses only synthetic payloads and temporary SQLite databases. Test receipts are not real donations; no external provider or bank interaction, production migration, webhook registration, signing, payout account creation, or deployment is performed. Actual delivery and settlement cannot be verified until the creator's lawful merchant onboarding and explicit user-authorized isolated QA.
